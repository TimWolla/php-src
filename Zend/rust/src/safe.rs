/*
   +----------------------------------------------------------------------+
   | Copyright © The PHP Group and Contributors.                          |
   +----------------------------------------------------------------------+
   | This source file is subject to the Modified BSD License that is      |
   | bundled with this package in the file LICENSE, and is available      |
   | through the World Wide Web at <https://www.php.net/license/>.        |
   |                                                                      |
   | SPDX-License-Identifier: BSD-3-Clause                                |
   +----------------------------------------------------------------------+
*/


//! Safe wrappers around the bindings and the raw types in this crate. They do not exist in C: The
//! invariants that a C function silently relies on (this pointer is valid, this zval is a
//! string, the return value is initialized on success, …) are part of a type here. They
//! are established once by an `unsafe` constructor and can be relied on afterwards.

#![deny(unsafe_op_in_unsafe_fn)]

use crate::*;
use core::ffi::{CStr, c_int, c_void};
use core::marker::PhantomData;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr::NonNull;

/// Proof of running within a call from the engine, i.e. in a thread of PHP and during a request.
/// Everything that accesses the state of the engine without having a value that belongs to it
/// already requires one: creating a string, throwing an exception, … It does not exist at
/// runtime.
///
/// It cannot be sent to another thread, because raw pointers cannot be. `'php` is the duration of
/// the call. It is part of every value that is created, thus neither the token nor any of the
/// values can be stored in a static or a thread-local, where it would outlive the request.
///
/// php_function!() and php_method!() provide it as an optional parameter.
#[derive(Clone, Copy)]
pub struct Php<'php>(PhantomData<(&'php (), *mut ())>);

impl Php<'_> {
	/// For functions that are called by C.
	///
	/// # Safety
	/// The current thread must be one of PHP and must execute a request, or the startup or shutdown
	/// of a module, during '_.
	#[inline]
	pub unsafe fn assume() -> Self {
		Self(PhantomData)
	}
}

/// Proof that EG(exception) is set, the equivalent of RETURN_THROWS().
#[must_use]
pub struct Thrown(());

pub type ZResult<T> = Result<T, Thrown>;

impl Thrown {
	/// For functions that report failure by means of their return value.
	#[inline]
	pub fn new(php: Php) -> Self {
		debug_assert!(has_exception(php));
		Self(())
	}
}

#[inline]
fn has_exception(_php: Php) -> bool {
	unsafe { !(*executor_globals()).exception.is_null() }
}

/// `if (EG(exception)) { RETURN_THROWS(); }`
#[inline]
pub fn check_exception(php: Php) -> ZResult<()> {
	if has_exception(php) { Err(Thrown::new(php)) } else { Ok(()) }
}

#[cold]
pub fn argument_value_error(php: Php, arg_num: u32, message: &CStr) -> Thrown {
	unsafe { zend_argument_value_error(arg_num, c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new(php)
}

#[cold]
pub fn throw_exception(php: Php, ce: ClassEntry, message: &CStr, code: zend_long) -> Thrown {
	unsafe { zend_throw_exception(ce.0, message.as_ptr(), code) };
	Thrown::new(php)
}

#[cold]
pub fn throw_error(php: Php, ce: ClassEntry, message: &CStr) -> Thrown {
	unsafe { zend_throw_error(ce.0, c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new(php)
}

#[cold]
pub fn value_error(php: Php, message: &CStr) -> Thrown {
	unsafe { zend_value_error(c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new(php)
}

#[cold]
pub fn argument_must_not_be_empty_error(php: Php, arg_num: u32) -> Thrown {
	unsafe { zend_argument_must_not_be_empty_error(arg_num) };
	Thrown::new(php)
}

/// zend_error(E_DEPRECATED). This might call a userland error handler, which is able to
/// call back into the current object and might throw. Just like in C it is not checked for
/// an exception.
#[cold]
pub fn deprecated(_php: Php, message: &CStr) {
	unsafe { zend_error(E_DEPRECATED as c_int, c"%s".as_ptr(), message.as_ptr()) };
}

/// The memory a C function was asked to write to. `ptr` may be null if `len` is 0.
///
/// # Safety
/// `ptr` must be valid for writing `len` bytes during 'a and must not be used otherwise.
#[inline]
pub unsafe fn bytes_from_raw_mut<'a>(ptr: *mut c_void, len: usize) -> &'a mut [MaybeUninit<u8>] {
	if len == 0 { &mut [] } else { unsafe { core::slice::from_raw_parts_mut(ptr.cast(), len) } }
}

/// A plain value without padding, for which every bit pattern is valid.
///
/// # Safety
/// The type must fulfil this description.
pub unsafe trait Pod: Copy {
	#[inline]
	fn as_bytes(&self) -> &[u8] {
		unsafe { core::slice::from_raw_parts((&raw const *self).cast(), size_of::<Self>()) }
	}

	#[inline]
	fn as_bytes_mut(&mut self) -> &mut [u8] {
		unsafe { core::slice::from_raw_parts_mut((&raw mut *self).cast(), size_of::<Self>()) }
	}
}

unsafe impl Pod for u8 {}
unsafe impl Pod for u32 {}
unsafe impl Pod for i32 {}
unsafe impl Pod for u64 {}
unsafe impl Pod for i64 {}
unsafe impl Pod for u128 {}
unsafe impl<T: Pod, const N: usize> Pod for [T; N] {}

#[derive(Clone, Copy)]
pub struct ClassEntry(*mut zend_class_entry);

impl ClassEntry {
	/// # Safety
	/// `ce` must be a registered class that lives until the end of the request.
	#[inline]
	pub unsafe fn from_ptr(ce: *mut zend_class_entry) -> Self {
		Self(ce)
	}

	#[inline]
	pub fn as_ptr(self) -> *mut zend_class_entry {
		self.0
	}

	pub fn Exception() -> Self {
		unsafe { Self::from_ptr(zend_ce_exception) }
	}
}

/// An owned value, it is released when dropped.
pub struct ZVal<'php>(zval, PhantomData<Php<'php>>);

impl<'php> ZVal<'php> {
	/// # Safety
	/// `zv` must be valid. The reference is taken over.
	#[inline]
	pub unsafe fn from_raw(zv: zval) -> Self {
		Self(zv, PhantomData)
	}

	#[inline]
	pub fn null() -> Self {
		Self(zval::null(), PhantomData)
	}

	#[inline]
	pub fn empty_array() -> Self {
		Self(zval::empty_array(), PhantomData)
	}

	#[inline]
	pub fn as_mut_ptr(&mut self) -> *mut zval {
		&mut self.0
	}

	#[inline]
	pub fn into_raw(self) -> zval {
		ManuallyDrop::new(self).0
	}

	#[inline]
	pub fn is_array(&self) -> bool {
		self.0.is_array()
	}

	/// The string, following a reference. None if it is not a string.
	#[inline]
	pub fn deref_str(&self) -> Option<ZStr<'_>> {
		unsafe { self.0.deref().as_zstr() }
	}
}

impl Drop for ZVal<'_> {
	#[inline]
	fn drop(&mut self) {
		unsafe { zval_ptr_dtor(&mut self.0) }
	}
}

impl From<zend_long> for ZVal<'_> {
	#[inline]
	fn from(l: zend_long) -> Self {
		Self(zval::long(l), PhantomData)
	}
}

impl<'php> From<ZString<'php>> for ZVal<'php> {
	#[inline]
	fn from(s: ZString<'php>) -> Self {
		Self(unsafe { zval::string(s.into_raw()) }, PhantomData)
	}
}

impl<'php> From<ZArray<'php>> for ZVal<'php> {
	#[inline]
	fn from(a: ZArray<'php>) -> Self {
		a.0
	}
}

impl zval {
	/// Same as as_string(), the string is borrowed from the zval.
	#[inline]
	pub fn as_zstr(&self) -> Option<ZStr<'_>> {
		self.as_string().map(|s| unsafe { ZStr::from_ptr(s) })
	}
}

/// A string that is kept alive by someone else for 'a.
#[derive(Clone, Copy)]
pub struct ZStr<'a>(NonNull<zend_string>, PhantomData<&'a zend_string>);

impl<'a> ZStr<'a> {
	/// # Safety
	/// `s` must be a valid string that is neither modified nor freed during 'a.
	#[inline]
	pub unsafe fn from_ptr(s: *mut zend_string) -> Self {
		Self(unsafe { NonNull::new_unchecked(s) }, PhantomData)
	}

	/// Another reference to the same string, the equivalent of ZVAL_STR_COPY().
	#[inline]
	pub fn to_owned<'php>(self, _php: Php<'php>) -> ZString<'php> {
		unsafe { ZString::from_raw(zend_string_copy(self.0.as_ptr())) }
	}

	#[inline]
	pub fn as_bytes(self) -> &'a [u8] {
		unsafe { core::slice::from_raw_parts(zend_string::val(self.0.as_ptr()).cast(), (*self.0.as_ptr()).len) }
	}
}

/// An owned reference to a string, it is released when dropped.
pub struct ZString<'php>(NonNull<zend_string>, PhantomData<Php<'php>>);

impl<'php> ZString<'php> {
	/// zend_string_init()
	#[inline]
	pub fn from_bytes(php: Php<'php>, bytes: &[u8]) -> Self {
		ZStringBuilder::from_bytes(php, bytes).finish()
	}

	/// # Safety
	/// `s` must be a valid, non-persistent string. The reference is taken over.
	#[inline]
	pub unsafe fn from_raw(s: *mut zend_string) -> Self {
		Self(unsafe { NonNull::new_unchecked(s) }, PhantomData)
	}

	#[inline]
	pub fn into_raw(self) -> *mut zend_string {
		ManuallyDrop::new(self).0.as_ptr()
	}
}

impl Drop for ZString<'_> {
	fn drop(&mut self) {
		unsafe { zend_string_release_ex(self.0.as_ptr(), false) }
	}
}

/// zend_string_alloc() followed by filling the string from the start to the end. The
/// length is always checked and the string is freed if it is not finished.
pub struct ZStringBuilder<'php> {
	s: NonNull<zend_string>,
	len: usize,
	capacity: usize,
	php: PhantomData<Php<'php>>,
}

impl<'php> ZStringBuilder<'php> {
	#[inline]
	pub fn new(_php: Php<'php>, capacity: usize) -> Self {
		assert!(capacity <= zend_long::MAX as usize);
		Self {
			s: unsafe { NonNull::new_unchecked(zend_string_alloc(capacity, false)) },
			len: 0,
			capacity,
			php: PhantomData,
		}
	}

	#[inline]
	pub fn remaining(&self) -> usize {
		self.capacity - self.len
	}

	/// zend_string_init(), but the content can still be modified.
	#[inline]
	pub fn from_bytes(php: Php<'php>, bytes: &[u8]) -> Self {
		let mut builder = Self::new(php, bytes.len());
		unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), zend_string::val(builder.s.as_ptr()).cast(), bytes.len()) };
		builder.len = bytes.len();
		builder
	}

	/// The part that is filled already.
	#[inline]
	pub fn as_bytes_mut(&mut self) -> &mut [u8] {
		unsafe { core::slice::from_raw_parts_mut(zend_string::val(self.s.as_ptr()).cast(), self.len) }
	}

	/// Has `fill` initialize the entire remaining part.
	///
	/// # Safety
	/// If `fill` returns Ok, then it must have initialized all of the bytes.
	#[inline]
	pub unsafe fn fill_with<E>(&mut self, fill: impl FnOnce(&mut [MaybeUninit<u8>]) -> Result<(), E>) -> Result<(), E> {
		fill(unsafe { bytes_from_raw_mut(zend_string::val(self.s.as_ptr()).add(self.len).cast(), self.remaining()) })?;
		self.len = self.capacity;
		Ok(())
	}

	#[inline]
	pub fn push<const N: usize>(&mut self, bytes: [u8; N]) {
		assert!(self.remaining() >= N);
		unsafe { zend_string::val(self.s.as_ptr()).add(self.len).cast::<[u8; N]>().write_unaligned(bytes) };
		self.len += N;
	}

	/// The string must have been filled entirely.
	#[inline]
	pub fn finish(self) -> ZString<'php> {
		assert!(self.remaining() == 0);
		let this = ManuallyDrop::new(self);
		unsafe {
			*zend_string::val(this.s.as_ptr()).add(this.len) = 0;
			ZString::from_raw(this.s.as_ptr())
		}
	}
}

impl Drop for ZStringBuilder<'_> {
	fn drop(&mut self) {
		unsafe { zend_string_efree(self.s.as_ptr()) }
	}
}

/// An array that is kept alive and not modified for 'a.
#[derive(Clone, Copy)]
pub struct ZArr<'a>(NonNull<HashTable>, PhantomData<&'a HashTable>);

impl<'a> ZArr<'a> {
	/// # Safety
	/// `ht` must be a valid array that is neither modified nor freed during 'a.
	#[inline]
	pub unsafe fn from_ptr(ht: *mut HashTable) -> Self {
		Self(unsafe { NonNull::new_unchecked(ht) }, PhantomData)
	}

	#[inline]
	pub fn as_ptr(self) -> *mut HashTable {
		self.0.as_ptr()
	}

	#[inline]
	pub fn len(self) -> u32 {
		unsafe { zend_hash_num_elements(self.0.as_ptr()) }
	}

	/// zend_hash_index_find()
	#[inline]
	fn get(self, index: zend_ulong) -> Option<&'a zval> {
		unsafe { zend_hash_index_find(self.0.as_ptr(), index).as_ref() }
	}

	/* The value at the given index if it has the expected type. */

	#[inline]
	pub fn get_long(self, index: zend_ulong) -> Option<zend_long> {
		self.get(index)?.as_long()
	}

	#[inline]
	pub fn get_str(self, index: zend_ulong) -> Option<ZStr<'a>> {
		self.get(index)?.as_zstr()
	}

	#[inline]
	pub fn get_array(self, index: zend_ulong) -> Option<ZArr<'a>> {
		self.get(index)?.as_array().map(|ht| unsafe { ZArr::from_ptr(ht) })
	}

	/// A borrowed zval for C functions that only read from it. It must not be released.
	#[inline]
	pub fn as_zval(self) -> ManuallyDrop<ZVal<'a>> {
		ManuallyDrop::new(ZVal(zval::array(self.0.as_ptr()), PhantomData))
	}

	/// zend_array_dup()
	#[inline]
	pub fn dup<'php>(self, _php: Php<'php>) -> ZArray<'php> {
		unsafe { ZArray::from_raw(zend_array_dup(self.0.as_ptr())) }
	}
}

/// An array that is exclusively owned by someone else and can be modified.
pub struct ZArrMut<'a>(NonNull<HashTable>, PhantomData<&'a mut HashTable>);

impl ZArrMut<'_> {
	/// # Safety
	/// `ht` must be a valid array that nothing else accesses during '_.
	#[inline]
	pub unsafe fn from_ptr(ht: *mut HashTable) -> Self {
		Self(unsafe { NonNull::new_unchecked(ht) }, PhantomData)
	}

	/// zend_hash_next_index_insert()
	#[inline]
	pub fn push<'v>(&mut self, value: impl Into<ZVal<'v>>) {
		let mut zv = value.into().into_raw();
		unsafe { zend_hash_next_index_insert(self.0.as_ptr(), &mut zv) };
	}

	/// zend_hash_str_add(), the key must not exist yet.
	#[inline]
	pub fn add<'v>(&mut self, key: &CStr, value: impl Into<ZVal<'v>>) {
		let mut zv = value.into().into_raw();
		unsafe { zend_hash_str_add(self.0.as_ptr(), key.as_ptr(), key.count_bytes(), &mut zv) };
	}
}

/// An owned array with a reference count of 1, it is released when dropped.
pub struct ZArray<'php>(ZVal<'php>);

impl<'php> ZArray<'php> {
	/// # Safety
	/// `ht` must be a valid array with a reference count of 1. The reference is taken over.
	#[inline]
	pub unsafe fn from_raw(ht: *mut HashTable) -> Self {
		Self(ZVal(zval::array(ht), PhantomData))
	}

	/// array_init()
	#[inline]
	pub fn new(_php: Php<'php>) -> Self {
		unsafe { Self::from_raw(_zend_new_array_0()) }
	}

	#[inline]
	pub fn as_mut(&mut self) -> ZArrMut<'_> {
		unsafe { ZArrMut::from_ptr(self.as_ptr()) }
	}

	#[inline]
	pub fn as_mut_ptr(&mut self) -> *mut zval {
		self.0.as_mut_ptr()
	}

	#[inline]
	pub fn as_ptr(&self) -> *mut HashTable {
		unsafe { self.0.0.value.arr }
	}
}

/// An object that is kept alive by someone else for 'a.
#[derive(Clone, Copy)]
pub struct ZObj<'a>(NonNull<zend_object>, PhantomData<&'a zend_object>);

impl<'a> ZObj<'a> {
	/// The object belongs to the current thread and there is no way to send it to another one.
	#[inline]
	fn php(self) -> Php<'a> {
		unsafe { Php::assume() }
	}

	/// # Safety
	/// `object` must be a valid object that is not freed during 'a.
	#[inline]
	pub unsafe fn from_ptr(object: *mut zend_object) -> Self {
		Self(unsafe { NonNull::new_unchecked(object) }, PhantomData)
	}

	#[inline]
	pub fn as_ptr(self) -> *mut zend_object {
		self.0.as_ptr()
	}

	#[inline]
	pub fn to_owned<'php>(self, _php: Php<'php>) -> ZObject<'php> {
		unsafe { (*self.as_ptr()).gc.add_ref() };
		ZObject(self.0, PhantomData)
	}

	/// A copy of zend_std_get_properties()
	#[inline]
	pub fn dup_properties<'php>(self, php: Php<'php>) -> ZArray<'php> {
		unsafe { ZArr::from_ptr(zend_std_get_properties(self.as_ptr())).dup(php) }
	}

	/// object_properties_load()
	#[inline]
	pub fn load_properties(self, properties: ZArr) -> ZResult<()> {
		unsafe { object_properties_load(self.as_ptr(), properties.0.as_ptr()) };
		check_exception(self.php())
	}

	/// zend_read_property(), None if the property is not an object. Throws if it is not initialized.
	#[inline]
	pub fn read_property_object<'php>(self, php: Php<'php>, scope: ClassEntry, name: &CStr) -> ZResult<Option<ZObject<'php>>> {
		let mut rv = zval::undef();
		let zv = unsafe {
			zend_read_property(scope.0, self.as_ptr(), name.as_ptr(), name.count_bytes(), /* silent */ false, &mut rv)
		};
		check_exception(php)?;
		Ok(unsafe { (*zv).as_object().map(|object| ZObj::from_ptr(object).to_owned(php)) })
	}

	/// zend_update_property()
	#[inline]
	pub fn update_property(self, scope: ClassEntry, name: &CStr, value: ZObj) -> ZResult<()> {
		let mut zv = zval::object(value.as_ptr());
		/* Adds a reference on its own. */
		unsafe { zend_update_property(scope.0, self.as_ptr(), name.as_ptr(), name.count_bytes(), &mut zv) };
		check_exception(self.php())
	}
}

/// An owned reference to an object, it is released when dropped.
pub struct ZObject<'php>(NonNull<zend_object>, PhantomData<Php<'php>>);

impl<'php> ZObject<'php> {
	/// object_init_ex()
	#[inline]
	pub fn new(php: Php<'php>, ce: ClassEntry) -> ZResult<Self> {
		let mut zv = zval::undef();
		if unsafe { object_init_ex(&mut zv, ce.0) } == FAILURE {
			return Err(Thrown::new(php));
		}
		Ok(Self(unsafe { NonNull::new_unchecked(zv.value.obj) }, PhantomData))
	}

	#[inline]
	pub fn as_ref(&self) -> ZObj<'_> {
		ZObj(self.0, PhantomData)
	}
}

impl Drop for ZObject<'_> {
	#[inline]
	fn drop(&mut self) {
		unsafe { zend_object_release(self.0.as_ptr()) }
	}
}

/// A method that is kept alive by its class for 'a.
#[derive(Clone, Copy)]
pub struct ZMethod<'a>(NonNull<zend_function>, PhantomData<&'a zend_function>);

impl ZMethod<'_> {
	/// # Safety
	/// `method` must be a valid non-static method that can be called without arguments.
	#[inline]
	pub unsafe fn from_ptr(method: *mut zend_function) -> Self {
		Self(unsafe { NonNull::new_unchecked(method) }, PhantomData)
	}

	/// zend_call_known_instance_method_with_0_params()
	///
	/// # Safety
	/// `object` must be an instance of the class that the method belongs to.
	#[inline]
	pub unsafe fn call<'php>(self, php: Php<'php>, object: ZObj) -> ZResult<ZVal<'php>> {
		let mut retval = ZVal(zval::undef(), PhantomData);
		unsafe { zend_call_known_instance_method_with_0_params(self.0.as_ptr(), object.as_ptr(), &mut retval.0) };
		check_exception(php)?;
		Ok(retval)
	}
}

/// A type that $this can be converted to.
pub trait FromThis {
	/// # Safety
	/// `object` must be a valid object of the class that `Self` is intended for.
	unsafe fn from_this(object: *mut zend_object) -> Self;
}

/// A value that can be returned to userland.
pub trait IntoReturnValue {
	/// # Safety
	/// `return_value` must be valid for writes.
	unsafe fn write(self, return_value: *mut zval);
}

impl IntoReturnValue for () {
	/* The return value already is initialized to null. */
	#[inline]
	unsafe fn write(self, _return_value: *mut zval) {}
}

impl IntoReturnValue for bool {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { (*return_value).set(zval::bool(self)) }
	}
}

impl IntoReturnValue for zend_long {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { (*return_value).set(zval::long(self)) }
	}
}

impl IntoReturnValue for f64 {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { (*return_value).set(zval::double(self)) }
	}
}

impl IntoReturnValue for ZString<'_> {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { (*return_value).set(zval::string(self.into_raw())) }
	}
}

impl IntoReturnValue for ZVal<'_> {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { (*return_value).set(self.into_raw()) }
	}
}

impl IntoReturnValue for ZArray<'_> {
	#[inline]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { self.0.write(return_value) }
	}
}

/// # Safety
/// Must be called with the parameters of a function.
#[doc(hidden)]
#[inline]
pub unsafe fn call_function<'a, R: IntoReturnValue>(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
	function: impl FnOnce(Args<'a>) -> ZResult<R>,
) {
	unsafe {
		if let Ok(result) = function(Args::from_ptr(execute_data)) {
			result.write(return_value);
		}
	}
}

/// # Safety
/// Must be called with the parameters of a non-static method of a class matching `T`.
#[doc(hidden)]
#[inline]
pub unsafe fn call_method<'a, T: FromThis, R: IntoReturnValue>(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
	method: impl FnOnce(T, Args<'a>) -> ZResult<R>,
) {
	unsafe {
		let this = T::from_this((*execute_data).this_object());
		if let Ok(result) = method(this, Args::from_ptr(execute_data)) {
			result.write(return_value);
		}
	}
}

/// PHP_METHOD(): Defines a method with a body that is safe Rust. The arginfo guarantees that the method
/// is registered with the class in its name, `$this_type` needs to match that class.
///
/// The parameter `php: Php` is optional. The result may only borrow from `Args`, thus
/// `$this_type` must not have a lifetime if the result does.
#[macro_export]
macro_rules! php_method {
	(fn $name:ident($this:ident: $this_type:ty, $php:ident: Php, $args:ident: Args) -> $result:ty $body:block) => {
		$crate::php_method! {
			fn $name($this: $this_type, $args: Args) -> $result {
				let $php = $args.php();
				$body
			}
		}
	};
	(fn $name:ident($this:ident: $this_type:ty, $args:ident: Args) -> $result:ty $body:block) => {
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name(
			execute_data: *mut $crate::zend_execute_data,
			return_value: *mut $crate::zval,
		) {
			#[inline]
			fn body($this: $this_type, $args: $crate::Args) -> $crate::ZResult<$result> $body

			unsafe { $crate::call_method(execute_data, return_value, body) }
		}
	};
}

/// PHP_FUNCTION(): Defines a function with a body that is safe Rust.
///
/// The parameter `php: Php` is optional.
#[macro_export]
macro_rules! php_function {
	($(#[$attribute:meta])* fn $name:ident($php:ident: Php, $args:ident: Args) -> $result:ty $body:block) => {
		$crate::php_function! {
			$(#[$attribute])*
			fn $name($args: Args) -> $result {
				let $php = $args.php();
				$body
			}
		}
	};
	($(#[$attribute:meta])* fn $name:ident($args:ident: Args) -> $result:ty $body:block) => {
		$(#[$attribute])*
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name(
			execute_data: *mut $crate::zend_execute_data,
			return_value: *mut $crate::zval,
		) {
			#[inline]
			fn body($args: $crate::Args) -> $crate::ZResult<$result> $body

			unsafe { $crate::call_function(execute_data, return_value, body) }
		}
	};
}
