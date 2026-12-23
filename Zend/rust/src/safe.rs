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


//! Safe wrappers around the C-like functions in this crate. They do not exist in C: The
//! invariants that a C function silently relies on (this pointer is valid, this zval is a
//! string, the return value is initialized on success, …) are part of a type here. They
//! are established once by an `unsafe` constructor and can be relied on afterwards.

#![deny(unsafe_op_in_unsafe_fn)]

use crate::*;
use core::ffi::{CStr, c_int, c_void};
use core::marker::PhantomData;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr::{NonNull, null_mut};

/// Proof that EG(exception) is set, the equivalent of RETURN_THROWS().
#[must_use]
pub struct Thrown(());

pub type ZResult<T> = Result<T, Thrown>;

impl Thrown {
	/// For functions that report failure by means of their return value.
	#[inline(always)]
	pub fn new() -> Self {
		ZEND_ASSERT!(has_exception());
		Self(())
	}
}

#[inline(always)]
fn has_exception() -> bool {
	unsafe { !EG!(exception).is_null() }
}

/// `if (EG(exception)) { RETURN_THROWS(); }`
#[inline(always)]
pub fn check_exception() -> ZResult<()> {
	if has_exception() { Err(Thrown::new()) } else { Ok(()) }
}

#[cold]
pub fn argument_value_error(arg_num: u32, message: &CStr) -> Thrown {
	unsafe { zend_argument_value_error(arg_num, c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new()
}

#[cold]
pub fn throw_exception(ce: ClassEntry, message: &CStr, code: zend_long) -> Thrown {
	unsafe { zend_throw_exception(ce.0, message.as_ptr(), code) };
	Thrown::new()
}

#[cold]
pub fn throw_error(ce: ClassEntry, message: &CStr) -> Thrown {
	unsafe { zend_throw_error(ce.0, c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new()
}

#[cold]
pub fn value_error(message: &CStr) -> Thrown {
	unsafe { zend_value_error(c"%s".as_ptr(), message.as_ptr()) };
	Thrown::new()
}

#[cold]
pub fn argument_must_not_be_empty_error(arg_num: u32) -> Thrown {
	unsafe { zend_argument_must_not_be_empty_error(arg_num) };
	Thrown::new()
}

/// zend_error(E_DEPRECATED). This might call a userland error handler, which is able to
/// call back into the current object and might throw. Just like in C it is not checked for
/// an exception.
#[cold]
pub fn deprecated(message: &CStr) {
	unsafe { zend_error(E_DEPRECATED as c_int, c"%s".as_ptr(), message.as_ptr()) };
}

/// The memory a C function was asked to write to. `ptr` may be null if `len` is 0.
///
/// # Safety
/// `ptr` must be valid for writing `len` bytes during 'a and must not be used otherwise.
#[inline(always)]
pub unsafe fn bytes_from_raw_mut<'a>(ptr: *mut c_void, len: usize) -> &'a mut [MaybeUninit<u8>] {
	if len == 0 { &mut [] } else { unsafe { core::slice::from_raw_parts_mut(ptr.cast(), len) } }
}

/// A plain value without padding, for which every bit pattern is valid.
///
/// # Safety
/// The type must fulfil this description.
pub unsafe trait Pod: Copy {
	#[inline(always)]
	fn as_bytes(&self) -> &[u8] {
		unsafe { core::slice::from_raw_parts((&raw const *self).cast(), size_of::<Self>()) }
	}

	#[inline(always)]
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
	#[inline(always)]
	pub unsafe fn from_ptr(ce: *mut zend_class_entry) -> Self {
		Self(ce)
	}

	pub fn Exception() -> Self {
		unsafe { Self::from_ptr(zend_ce_exception) }
	}
}

/// An owned value, it is released when dropped.
pub struct ZVal(zval);

impl ZVal {
	#[inline(always)]
	pub fn null() -> Self {
		let mut zv = zval_uninit();
		zv.u1.type_info = IS_NULL;
		Self(zv)
	}

	/// ZVAL_EMPTY_ARRAY()
	#[inline(always)]
	pub fn empty_array() -> Self {
		let mut zv = zval_uninit();
		unsafe { ZVAL_EMPTY_ARRAY(&mut zv) };
		Self(zv)
	}

	#[inline(always)]
	pub fn as_mut_ptr(&mut self) -> *mut zval {
		&mut self.0
	}

	#[inline(always)]
	pub fn into_raw(self) -> zval {
		ManuallyDrop::new(self).0
	}

	#[inline(always)]
	pub fn is_array(&self) -> bool {
		unsafe { Z_TYPE_P(&self.0) == IS_ARRAY }
	}

	/// The string, following a reference. None if it is not a string.
	#[inline(always)]
	pub fn deref_str(&self) -> Option<ZStr<'_>> {
		unsafe {
			let mut zv: *const zval = &self.0;
			if Z_ISREF_P(zv) {
				zv = Z_REFVAL_P(zv);
			}
			if Z_TYPE_P(zv) == IS_STRING { Some(ZStr::from_ptr(Z_STR_P(zv))) } else { None }
		}
	}
}

impl Drop for ZVal {
	#[inline(always)]
	fn drop(&mut self) {
		unsafe { zval_ptr_dtor(&mut self.0) }
	}
}

impl From<zend_long> for ZVal {
	#[inline(always)]
	fn from(l: zend_long) -> Self {
		let mut zv = zval_uninit();
		unsafe { ZVAL_LONG(&mut zv, l) };
		Self(zv)
	}
}

impl From<ZString> for ZVal {
	#[inline(always)]
	fn from(s: ZString) -> Self {
		let mut zv = zval_uninit();
		unsafe { ZVAL_STR(&mut zv, s.into_raw()) };
		Self(zv)
	}
}

impl From<ZArray> for ZVal {
	#[inline(always)]
	fn from(a: ZArray) -> Self {
		a.0
	}
}

/// A string that is kept alive by someone else for 'a.
#[derive(Clone, Copy)]
pub struct ZStr<'a>(NonNull<zend_string>, PhantomData<&'a zend_string>);

impl<'a> ZStr<'a> {
	/// # Safety
	/// `s` must be a valid string that is neither modified nor freed during 'a.
	#[inline(always)]
	pub unsafe fn from_ptr(s: *mut zend_string) -> Self {
		Self(unsafe { NonNull::new_unchecked(s) }, PhantomData)
	}

	/// Another reference to the same string, the equivalent of ZVAL_STR_COPY().
	#[inline(always)]
	pub fn to_owned(self) -> ZString {
		unsafe { ZString::from_raw(zend_string_copy(self.0.as_ptr())) }
	}

	#[inline(always)]
	pub fn as_bytes(self) -> &'a [u8] {
		unsafe { core::slice::from_raw_parts(ZSTR_VAL(self.0.as_ptr()).cast(), ZSTR_LEN(self.0.as_ptr())) }
	}
}

impl Default for ZStr<'_> {
	#[inline(always)]
	fn default() -> Self {
		unsafe { Self::from_ptr(zend_empty_string) }
	}
}

/// An owned reference to a string, it is released when dropped.
pub struct ZString(NonNull<zend_string>);

impl ZString {
	/// # Safety
	/// `s` must be a valid, non-persistent string. The reference is taken over.
	#[inline(always)]
	pub unsafe fn from_raw(s: *mut zend_string) -> Self {
		Self(unsafe { NonNull::new_unchecked(s) })
	}

	#[inline(always)]
	pub fn into_raw(self) -> *mut zend_string {
		ManuallyDrop::new(self).0.as_ptr()
	}
}

impl Drop for ZString {
	fn drop(&mut self) {
		unsafe { zend_string_release_ex(self.0.as_ptr(), false) }
	}
}

/// zend_string_alloc() followed by filling the string from the start to the end. The
/// length is always checked and the string is freed if it is not finished.
pub struct ZStringBuilder {
	s: NonNull<zend_string>,
	len: usize,
	capacity: usize,
}

impl ZStringBuilder {
	#[inline(always)]
	pub fn new(capacity: usize) -> Self {
		assert!(capacity <= zend_long::MAX as usize);
		Self {
			s: unsafe { NonNull::new_unchecked(zend_string_alloc(capacity, false)) },
			len: 0,
			capacity,
		}
	}

	#[inline(always)]
	pub fn remaining(&self) -> usize {
		self.capacity - self.len
	}

	/// zend_string_init(), but the content can still be modified.
	#[inline(always)]
	pub fn from_bytes(bytes: &[u8]) -> Self {
		let mut builder = Self::new(bytes.len());
		unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ZSTR_VAL(builder.s.as_ptr()).cast(), bytes.len()) };
		builder.len = bytes.len();
		builder
	}

	/// The part that is filled already.
	#[inline(always)]
	pub fn as_bytes_mut(&mut self) -> &mut [u8] {
		unsafe { core::slice::from_raw_parts_mut(ZSTR_VAL(self.s.as_ptr()).cast(), self.len) }
	}

	/// Has `fill` initialize the entire remaining part.
	///
	/// # Safety
	/// If `fill` returns Ok, then it must have initialized all of the bytes.
	#[inline(always)]
	pub unsafe fn fill_with<E>(&mut self, fill: impl FnOnce(&mut [MaybeUninit<u8>]) -> Result<(), E>) -> Result<(), E> {
		fill(unsafe { bytes_from_raw_mut(ZSTR_VAL(self.s.as_ptr()).add(self.len).cast(), self.remaining()) })?;
		self.len = self.capacity;
		Ok(())
	}

	#[inline(always)]
	pub fn push<const N: usize>(&mut self, bytes: [u8; N]) {
		assert!(self.remaining() >= N);
		unsafe { ZSTR_VAL(self.s.as_ptr()).add(self.len).cast::<[u8; N]>().write_unaligned(bytes) };
		self.len += N;
	}

	/// The string must have been filled entirely.
	#[inline(always)]
	pub fn finish(self) -> ZString {
		assert!(self.remaining() == 0);
		let this = ManuallyDrop::new(self);
		unsafe {
			*ZSTR_VAL(this.s.as_ptr()).add(this.len) = 0;
			ZString::from_raw(this.s.as_ptr())
		}
	}
}

impl Drop for ZStringBuilder {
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
	#[inline(always)]
	pub unsafe fn from_ptr(ht: *mut HashTable) -> Self {
		Self(unsafe { NonNull::new_unchecked(ht) }, PhantomData)
	}

	#[inline(always)]
	pub fn len(self) -> u32 {
		unsafe { zend_hash_num_elements(self.0.as_ptr()) }
	}

	/// The value at the given index if it has the expected type.
	#[inline(always)]
	fn get(self, index: zend_ulong, expected_type: u32) -> Option<*mut zval> {
		unsafe {
			let zv = zend_hash_index_find(self.0.as_ptr(), index);
			if zv.is_null() || Z_TYPE_P(zv) != expected_type { None } else { Some(zv) }
		}
	}

	#[inline(always)]
	pub fn get_long(self, index: zend_ulong) -> Option<zend_long> {
		self.get(index, IS_LONG).map(|zv| unsafe { Z_LVAL_P(zv) })
	}

	#[inline(always)]
	pub fn get_str(self, index: zend_ulong) -> Option<ZStr<'a>> {
		self.get(index, IS_STRING).map(|zv| unsafe { ZStr::from_ptr(Z_STR_P(zv)) })
	}

	#[inline(always)]
	pub fn get_array(self, index: zend_ulong) -> Option<ZArr<'a>> {
		self.get(index, IS_ARRAY).map(|zv| unsafe { ZArr::from_ptr(Z_ARRVAL_P(zv)) })
	}

	/// A borrowed zval for C functions that only read from it. It must not be released.
	#[inline(always)]
	pub fn as_zval(self) -> ManuallyDrop<ZVal> {
		let mut zv = zval_uninit();
		unsafe { ZVAL_ARR(&mut zv, self.0.as_ptr()) };
		ManuallyDrop::new(ZVal(zv))
	}

	/// zend_array_dup()
	#[inline(always)]
	pub fn dup(self) -> ZArray {
		unsafe { ZArray::from_raw(zend_array_dup(self.0.as_ptr())) }
	}
}

impl Default for ZArr<'_> {
	#[inline(always)]
	fn default() -> Self {
		unsafe { Self::from_ptr((&raw const zend_empty_array).cast_mut()) }
	}
}

/// An array that is exclusively owned by someone else and can be modified.
pub struct ZArrMut<'a>(NonNull<HashTable>, PhantomData<&'a mut HashTable>);

impl ZArrMut<'_> {
	/// # Safety
	/// `ht` must be a valid array that nothing else accesses during '_.
	#[inline(always)]
	pub unsafe fn from_ptr(ht: *mut HashTable) -> Self {
		Self(unsafe { NonNull::new_unchecked(ht) }, PhantomData)
	}

	/// zend_hash_next_index_insert()
	#[inline(always)]
	pub fn push(&mut self, value: impl Into<ZVal>) {
		let mut zv = value.into().into_raw();
		unsafe { zend_hash_next_index_insert(self.0.as_ptr(), &mut zv) };
	}

	/// zend_hash_str_add(), the key must not exist yet.
	#[inline(always)]
	pub fn add(&mut self, key: &CStr, value: impl Into<ZVal>) {
		let mut zv = value.into().into_raw();
		unsafe { zend_hash_str_add(self.0.as_ptr(), key.as_ptr(), key.count_bytes(), &mut zv) };
	}
}

/// An owned array with a reference count of 1, it is released when dropped.
pub struct ZArray(ZVal);

impl ZArray {
	/// # Safety
	/// `ht` must be a valid array with a reference count of 1. The reference is taken over.
	#[inline(always)]
	pub unsafe fn from_raw(ht: *mut HashTable) -> Self {
		let mut zv = zval_uninit();
		unsafe { ZVAL_ARR(&mut zv, ht) };
		Self(ZVal(zv))
	}

	/// array_init()
	#[inline(always)]
	pub fn new() -> Self {
		unsafe { Self::from_raw(_zend_new_array_0()) }
	}

	#[inline(always)]
	pub fn as_mut(&mut self) -> ZArrMut<'_> {
		unsafe { ZArrMut::from_ptr(Z_ARRVAL_P(&self.0.0)) }
	}

	#[inline(always)]
	pub fn as_mut_ptr(&mut self) -> *mut zval {
		self.0.as_mut_ptr()
	}
}

/// An object that is kept alive by someone else for 'a.
#[derive(Clone, Copy)]
pub struct ZObj<'a>(NonNull<zend_object>, PhantomData<&'a zend_object>);

impl<'a> ZObj<'a> {
	/// # Safety
	/// `object` must be a valid object that is not freed during 'a.
	#[inline(always)]
	pub unsafe fn from_ptr(object: *mut zend_object) -> Self {
		Self(unsafe { NonNull::new_unchecked(object) }, PhantomData)
	}

	#[inline(always)]
	pub fn as_ptr(self) -> *mut zend_object {
		self.0.as_ptr()
	}

	#[inline(always)]
	pub fn to_owned(self) -> ZObject {
		unsafe { GC_ADDREF(self.as_ptr()) };
		ZObject(self.0)
	}

	/// A copy of zend_std_get_properties()
	#[inline(always)]
	pub fn dup_properties(self) -> ZArray {
		unsafe { ZArr::from_ptr(zend_std_get_properties(self.as_ptr())).dup() }
	}

	/// object_properties_load()
	#[inline(always)]
	pub fn load_properties(self, properties: ZArr) -> ZResult<()> {
		unsafe { object_properties_load(self.as_ptr(), properties.0.as_ptr()) };
		check_exception()
	}

	/// zend_read_property(), None if the property is not initialized or not an object.
	#[inline(always)]
	pub fn read_property_object(self, scope: ClassEntry, name: &CStr) -> Option<ZObject> {
		let mut rv = zval_uninit();
		unsafe {
			let zv = zend_read_property(scope.0, self.as_ptr(), name.as_ptr(), name.count_bytes(), /* silent */ true, &mut rv);
			if Z_TYPE_P(zv) == IS_OBJECT { Some(ZObj::from_ptr(Z_OBJ_P(zv)).to_owned()) } else { None }
		}
	}

	/// zend_update_property()
	#[inline(always)]
	pub fn update_property(self, scope: ClassEntry, name: &CStr, value: ZObj) -> ZResult<()> {
		let mut zv = zval_uninit();
		zv.value.obj = value.as_ptr();
		zv.u1.type_info = IS_OBJECT_EX;
		/* Adds a reference on its own. */
		unsafe { zend_update_property(scope.0, self.as_ptr(), name.as_ptr(), name.count_bytes(), &mut zv) };
		check_exception()
	}
}

/// An owned reference to an object, it is released when dropped.
pub struct ZObject(NonNull<zend_object>);

impl ZObject {
	/// object_init_ex()
	#[inline(always)]
	pub fn new(ce: ClassEntry) -> ZResult<Self> {
		let mut zv = zval_uninit();
		if unsafe { object_init_ex(&mut zv, ce.0) } == FAILURE {
			return Err(Thrown::new());
		}
		Ok(Self(unsafe { NonNull::new_unchecked(Z_OBJ_P(&zv)) }))
	}

	#[inline(always)]
	pub fn as_ref(&self) -> ZObj<'_> {
		ZObj(self.0, PhantomData)
	}
}

impl Drop for ZObject {
	#[inline(always)]
	fn drop(&mut self) {
		unsafe { OBJ_RELEASE(self.0.as_ptr()) }
	}
}

/// A method that is kept alive by its class for 'a.
#[derive(Clone, Copy)]
pub struct ZMethod<'a>(NonNull<zend_function>, PhantomData<&'a zend_function>);

impl ZMethod<'_> {
	/// # Safety
	/// `method` must be a valid non-static method that can be called without arguments.
	#[inline(always)]
	pub unsafe fn from_ptr(method: *mut zend_function) -> Self {
		Self(unsafe { NonNull::new_unchecked(method) }, PhantomData)
	}

	/// zend_call_known_instance_method_with_0_params()
	///
	/// # Safety
	/// `object` must be an instance of the class that the method belongs to.
	#[inline(always)]
	pub unsafe fn call(self, object: ZObj) -> ZResult<ZVal> {
		let mut retval = ZVal(zval_uninit());
		unsafe { zend_call_known_instance_method_with_0_params(self.0.as_ptr(), object.as_ptr(), &mut retval.0) };
		check_exception()?;
		Ok(retval)
	}
}

/// The arguments of the current call. They can be parsed only once: Doing so might replace
/// an argument, invalidating everything that was obtained from it.
pub struct Args<'a>(*mut zend_execute_data, PhantomData<&'a zend_execute_data>);

impl<'a> Args<'a> {
	/// ZEND_NUM_ARGS()
	#[inline(always)]
	pub fn len(&self) -> u32 {
		unsafe { ZEND_NUM_ARGS(self.0) }
	}

	/// ZEND_PARSE_PARAMETERS_NONE()
	#[inline(always)]
	pub fn none(self) -> ZResult<()> {
		if self.len() != 0 {
			unsafe { zend_wrong_parameters_none_error() };
			return Err(Thrown::new());
		}
		Ok(())
	}

	/// Use PARSE_ARGS!() instead.
	#[doc(hidden)]
	#[inline(always)]
	pub fn start(self, min: u32, max: u32) -> ArgsParser<'a> {
		ArgsParser(unsafe { ZendParseParameters::start(self.0, min, max) }, PhantomData)
	}
}

#[doc(hidden)]
pub struct ArgsParser<'a>(ZendParseParameters, PhantomData<&'a zend_execute_data>);

pub enum StrOrLong<'a> {
	Str(ZStr<'a>),
	Long(zend_long),
}

impl<'a> ArgsParser<'a> {
	#[inline(always)]
	pub fn check_count(&mut self) -> bool {
		unsafe { self.0.check_count() }
	}

	#[inline(always)]
	pub fn end(self) -> ZResult<()> {
		if unsafe { self.0.end() } { Ok(()) } else { Err(Thrown::new()) }
	}

	#[inline(always)]
	pub fn Z_PARAM_OPTIONAL(&mut self) -> bool {
		unsafe { self.0.Z_PARAM_OPTIONAL() }
	}

	#[inline(always)]
	pub fn Z_PARAM_LONG(&mut self, dest: &mut zend_long) -> bool {
		unsafe { self.0.Z_PARAM_LONG(dest) }
	}

	#[inline(always)]
	pub fn Z_PARAM_LONG_OR_NULL(&mut self, dest: &mut Option<zend_long>) -> bool {
		let (mut long, mut is_null) = (0, true);
		let parsed = unsafe { self.0.Z_PARAM_LONG_OR_NULL(&mut long, &mut is_null) };
		if parsed {
			*dest = if is_null { None } else { Some(long) };
		}
		parsed
	}

	#[inline(always)]
	pub fn Z_PARAM_DOUBLE(&mut self, dest: &mut f64) -> bool {
		unsafe { self.0.Z_PARAM_DOUBLE(dest) }
	}

	/* The argument owns a reference to the value for the duration of the call. This makes
	 * the from_ptr() of the methods below valid. */

	#[inline(always)]
	pub fn Z_PARAM_STR(&mut self, dest: &mut ZStr<'a>) -> bool {
		let mut str = null_mut();
		let parsed = unsafe { self.0.Z_PARAM_STR(&mut str) };
		if parsed {
			*dest = unsafe { ZStr::from_ptr(str) };
		}
		parsed
	}

	#[inline(always)]
	pub fn Z_PARAM_ARRAY(&mut self, dest: &mut ZArr<'a>) -> bool {
		let mut ht = null_mut();
		let parsed = unsafe { self.0.Z_PARAM_ARRAY_HT(&mut ht) };
		if parsed {
			*dest = unsafe { ZArr::from_ptr(ht) };
		}
		parsed
	}

	#[inline(always)]
	pub fn Z_PARAM_OBJECT_OF_CLASS_OR_NULL(&mut self, dest: &mut Option<ZObj<'a>>, ce: ClassEntry) -> bool {
		let mut zv: *mut zval = null_mut();
		let parsed = unsafe { self.0.Z_PARAM_OBJECT_OF_CLASS_OR_NULL(&mut zv, ce.0) };
		if parsed {
			*dest = if zv.is_null() { None } else { Some(unsafe { ZObj::from_ptr(Z_OBJ_P(zv)) }) };
		}
		parsed
	}

	/// The case is returned as one of the generated ZEND_ENUM_* constants.
	#[inline(always)]
	pub fn Z_PARAM_ENUM(&mut self, dest: &mut c_int, ce: ClassEntry) -> bool {
		unsafe { self.0.Z_PARAM_ENUM(dest, ce.0) }
	}

	#[inline(always)]
	pub fn Z_PARAM_STR_OR_LONG_OR_NULL(&mut self, dest: &mut Option<StrOrLong<'a>>) -> bool {
		let (mut str, mut long, mut is_null) = (null_mut(), 0, true);
		if !unsafe { self.0.Z_PARAM_STR_OR_LONG_OR_NULL(&mut str, &mut long, &mut is_null) } {
			return false;
		}
		*dest = if is_null {
			None
		} else if str.is_null() {
			Some(StrOrLong::Long(long))
		} else {
			Some(StrOrLong::Str(unsafe { ZStr::from_ptr(str) }))
		};
		true
	}
}

/// ZEND_PARSE_PARAMETERS_START() to ZEND_PARSE_PARAMETERS_END() for `Args`.
#[macro_export]
macro_rules! PARSE_ARGS {
	($args:ident, $min:expr, $max:expr, {
		$( $z_param:ident($($arg:expr),*); )*
	}) => {{
		let mut zpp = $args.start($min, $max);
		'zpp: {
			if !zpp.check_count() { break 'zpp; }
			$( if !zpp.$z_param($($arg),*) { break 'zpp; } )*
		}
		zpp.end()
	}};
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
	#[inline(always)]
	unsafe fn write(self, _return_value: *mut zval) {}
}

impl IntoReturnValue for zend_long {
	#[inline(always)]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { ZVAL_LONG(return_value, self) }
	}
}

impl IntoReturnValue for f64 {
	#[inline(always)]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { ZVAL_DOUBLE(return_value, self) }
	}
}

impl IntoReturnValue for ZString {
	#[inline(always)]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { ZVAL_STR(return_value, self.into_raw()) }
	}
}

impl IntoReturnValue for ZVal {
	#[inline(always)]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { ZVAL_COPY_VALUE(return_value, &self.into_raw()) }
	}
}

impl IntoReturnValue for ZArray {
	#[inline(always)]
	unsafe fn write(self, return_value: *mut zval) {
		unsafe { self.0.write(return_value) }
	}
}

/// # Safety
/// Must be called with the parameters of a function.
#[doc(hidden)]
#[inline(always)]
pub unsafe fn call_function<'a, R: IntoReturnValue>(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
	function: impl FnOnce(Args<'a>) -> ZResult<R>,
) {
	if let Ok(result) = function(Args(execute_data, PhantomData)) {
		unsafe { result.write(return_value) };
	}
}

/// # Safety
/// Must be called with the parameters of a non-static method of a class matching `T`.
#[doc(hidden)]
#[inline(always)]
pub unsafe fn call_method<'a, T: FromThis, R: IntoReturnValue>(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
	method: impl FnOnce(T, Args<'a>) -> ZResult<R>,
) {
	unsafe {
		let this = T::from_this(Z_OBJ_P(ZEND_THIS(execute_data)));
		if let Ok(result) = method(this, Args(execute_data, PhantomData)) {
			result.write(return_value);
		}
	}
}

/// Defines a method with a body that is safe Rust. The arginfo guarantees that the method
/// is registered with the class in its name, `$this_type` needs to match that class.
#[macro_export]
macro_rules! PHP_METHOD {
	(fn $name:ident($this:ident: $this_type:ty, $args:ident: Args) -> $result:ty $body:block) => {
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name(
			execute_data: *mut $crate::zend_execute_data,
			return_value: *mut $crate::zval,
		) {
			#[inline(always)]
			fn body($this: $this_type, $args: $crate::Args) -> $crate::ZResult<$result> $body

			unsafe { $crate::call_method(execute_data, return_value, body) }
		}
	};
}

/// Defines a function with a body that is safe Rust.
#[macro_export]
macro_rules! PHP_FUNCTION {
	(fn $name:ident($args:ident: Args) -> $result:ty $body:block) => {
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name(
			execute_data: *mut $crate::zend_execute_data,
			return_value: *mut $crate::zval,
		) {
			#[inline(always)]
			fn body($args: $crate::Args) -> $crate::ZResult<$result> $body

			unsafe { $crate::call_function(execute_data, return_value, body) }
		}
	};
}
