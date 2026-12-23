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

//! Types for memory that outlives the request, the equivalent of pemalloc() with `persistent`
//! set: They use malloc() instead of ZendMM, the `memory_limit` does not apply. Unless the feature
//! "std" is enabled the types of the `alloc` crate always belong to the request instead. They cannot be used here, because Rust
//! does not support choosing the allocator of a Vec yet (`allocator_api`).
//!
//! The intended place for a value is the module globals. Do not keep one in a local variable
//! during a call into the engine: The destructor does not run in case of a zend_bailout() and
//! the memory is leaked for good, just like in C.
//!
//! This only contains what is needed so far.

#![deny(unsafe_op_in_unsafe_fn)]

use core::marker::PhantomData;
use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};
use core::ptr::NonNull;

/// A type that does not refer to memory of the current request. This prevents storing for
/// example an `alloc::string::String` or a `ZString` in a persistent container, which would
/// refer to freed memory in the next request.
///
/// # Safety
/// The type must fulfil this description, including everything that is reachable from it.
pub unsafe trait Persistent {}

macro_rules! persistent {
	($($type:ty),*) => { $( unsafe impl Persistent for $type {} )* };
}

persistent!((), bool, char, u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);
unsafe impl<T: Persistent> Persistent for Option<T> {}
unsafe impl<T: Persistent, const N: usize> Persistent for [T; N] {}
unsafe impl<T: Persistent> Persistent for Box<T> {}
unsafe impl<T: Persistent> Persistent for Vec<T> {}
unsafe impl Persistent for String {}

const fn assert_supported<T>() {
	assert!(size_of::<T>() > 0, "Zero-sized types are not supported");
	assert!(align_of::<T>() <= crate::PHP_RUST_ZEND_MM_ALIGNMENT as usize, "The alignment is not supported");
}

pub struct Box<T: Persistent>(NonNull<T>, PhantomData<T>);

/* SAFETY: Same as for T, the memory is not bound to a thread, unlike the one of ZendMM. */
unsafe impl<T: Persistent + Send> Send for Box<T> {}
unsafe impl<T: Persistent + Sync> Sync for Box<T> {}

impl<T: Persistent> Box<T> {
	pub fn new(value: T) -> Self {
		const { assert_supported::<T>() };

		/* Does not return if this fails. */
		let ptr: *mut T = unsafe { crate::zend_mm_call!(__zend_malloc(size_of::<T>())) }.cast();
		unsafe { ptr.write(value) };
		Self(unsafe { NonNull::new_unchecked(ptr) }, PhantomData)
	}

	/// To store the value in a struct that is defined in C.
	pub fn into_raw(self) -> *mut T {
		ManuallyDrop::new(self).0.as_ptr()
	}

	/// # Safety
	/// `ptr` must have been returned by into_raw() and is taken over.
	pub unsafe fn from_raw(ptr: *mut T) -> Self {
		Self(unsafe { NonNull::new_unchecked(ptr) }, PhantomData)
	}
}

impl<T: Persistent> Deref for Box<T> {
	type Target = T;

	#[inline]
	fn deref(&self) -> &T {
		unsafe { self.0.as_ref() }
	}
}

impl<T: Persistent> DerefMut for Box<T> {
	#[inline]
	fn deref_mut(&mut self) -> &mut T {
		unsafe { self.0.as_mut() }
	}
}

impl<T: Persistent> Drop for Box<T> {
	fn drop(&mut self) {
		unsafe {
			self.0.drop_in_place();
			crate::free(self.0.as_ptr().cast());
		}
	}
}

/// Everything that only reads or modifies existing elements is provided by the slice.
pub struct Vec<T: Persistent> {
	/// Dangling if the capacity is 0.
	ptr: NonNull<T>,
	len: usize,
	capacity: usize,
	elements: PhantomData<T>,
}

/* SAFETY: See Box. */
unsafe impl<T: Persistent + Send> Send for Vec<T> {}
unsafe impl<T: Persistent + Sync> Sync for Vec<T> {}

impl<T: Persistent> Vec<T> {
	/// Does not allocate.
	pub const fn new() -> Self {
		const { assert_supported::<T>() };

		Self { ptr: NonNull::dangling(), len: 0, capacity: 0, elements: PhantomData }
	}

	/// Make space for at least `additional` more elements.
	pub fn reserve(&mut self, additional: usize) {
		if self.capacity - self.len >= additional {
			return;
		}

		let required = self.len.checked_add(additional).expect("capacity overflow");
		let capacity = required.max(self.capacity.saturating_mul(2)).max(4);
		let size = capacity.checked_mul(size_of::<T>()).expect("capacity overflow");
		/* Do not free the memory of an empty Vec: It is not a valid pointer. */
		let old = if self.capacity == 0 { core::ptr::null_mut() } else { self.ptr.as_ptr() };

		/* Does not return if this fails. */
		let ptr = unsafe { crate::zend_mm_call!(__zend_realloc(old.cast(), size)) };
		self.ptr = unsafe { NonNull::new_unchecked(ptr.cast()) };
		self.capacity = capacity;
	}

	pub fn push(&mut self, value: T) {
		self.reserve(1);
		unsafe { self.ptr.add(self.len).write(value) };
		self.len += 1;
	}

	pub fn extend_from_slice(&mut self, values: &[T])
	where
		T: Copy,
	{
		self.reserve(values.len());
		unsafe { self.ptr.add(self.len).as_ptr().copy_from_nonoverlapping(values.as_ptr(), values.len()) };
		self.len += values.len();
	}
}

impl<T: Persistent> Default for Vec<T> {
	fn default() -> Self {
		Self::new()
	}
}

impl<T: Persistent> Deref for Vec<T> {
	type Target = [T];

	#[inline]
	fn deref(&self) -> &[T] {
		unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
	}
}

impl<T: Persistent> DerefMut for Vec<T> {
	#[inline]
	fn deref_mut(&mut self) -> &mut [T] {
		unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
	}
}

impl<T: Persistent> Drop for Vec<T> {
	fn drop(&mut self) {
		if self.capacity > 0 {
			unsafe {
				(&raw mut **self).drop_in_place();
				crate::free(self.ptr.as_ptr().cast());
			}
		}
	}
}

#[derive(Default)]
pub struct String(Vec<u8>);

impl String {
	/// Does not allocate.
	pub const fn new() -> Self {
		Self(Vec::new())
	}

	pub fn push_str(&mut self, s: &str) {
		self.0.extend_from_slice(s.as_bytes());
	}
}

impl From<&str> for String {
	fn from(s: &str) -> Self {
		let mut string = Self::new();
		string.push_str(s);
		string
	}
}

impl core::fmt::Write for String {
	fn write_str(&mut self, s: &str) -> core::fmt::Result {
		self.push_str(s);
		Ok(())
	}
}

impl Deref for String {
	type Target = str;

	#[inline]
	fn deref(&self) -> &str {
		/* SAFETY: It only consists of entire &str. */
		unsafe { core::str::from_utf8_unchecked(&self.0) }
	}
}
