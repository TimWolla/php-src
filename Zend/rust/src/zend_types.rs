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

//! The accessor macros of zend_types.h as methods of the type that they operate on.

use crate::*;

/* Reference counting: `(*object).gc.add_ref()` */

impl zend_refcounted_h {
	/// GC_ADDREF()
	#[inline]
	pub fn add_ref(&mut self) -> u32 {
		self.refcount += 1;
		self.refcount
	}

	/// GC_DELREF()
	#[inline]
	pub fn del_ref(&mut self) -> u32 {
		debug_assert!(self.refcount > 0);
		self.refcount -= 1;
		self.refcount
	}

	/// GC_TYPE_INFO()
	#[inline]
	pub fn type_info(&self) -> u32 {
		unsafe { self.u.type_info }
	}

	/// GC_FLAGS()
	#[inline]
	pub fn flags(&self) -> u32 {
		(self.type_info() & GC_FLAGS_MASK) >> GC_FLAGS_SHIFT
	}

	/// GC_MAY_LEAK()
	#[inline]
	pub fn may_leak(&self) -> bool {
		(self.type_info() & (GC_INFO_MASK | (GC_NOT_COLLECTABLE << GC_FLAGS_SHIFT))) == 0
	}
}

/* Creating zvals. This does not touch the reference count of the value. */

impl zval {
	#[inline]
	const fn new(value: zend_value, type_info: u32) -> Self {
		/* All-zero is IS_UNDEF. */
		let mut zv: Self = unsafe { core::mem::zeroed() };
		zv.value = value;
		zv.u1.type_info = type_info;
		zv
	}

	/// ZVAL_UNDEF()
	#[inline]
	pub const fn undef() -> Self {
		Self::new(zend_value { lval: 0 }, IS_UNDEF)
	}

	/// ZVAL_NULL()
	#[inline]
	pub const fn null() -> Self {
		Self::new(zend_value { lval: 0 }, IS_NULL)
	}

	/// ZVAL_BOOL()
	#[inline]
	pub const fn bool(b: bool) -> Self {
		Self::new(zend_value { lval: 0 }, if b { IS_TRUE } else { IS_FALSE })
	}

	/// ZVAL_LONG()
	#[inline]
	pub const fn long(lval: zend_long) -> Self {
		Self::new(zend_value { lval }, IS_LONG)
	}

	/// ZVAL_DOUBLE()
	#[inline]
	pub const fn double(dval: f64) -> Self {
		Self::new(zend_value { dval }, IS_DOUBLE)
	}

	/// ZVAL_STR()
	#[inline]
	pub unsafe fn string(s: *mut zend_string) -> Self {
		/* interned strings support */
		let type_info = if (*s).is_interned() { IS_INTERNED_STRING_EX } else { IS_STRING_EX };

		Self::new(zend_value { str_: s }, type_info)
	}

	/// ZVAL_ARR()
	#[inline]
	pub const fn array(arr: *mut zend_array) -> Self {
		Self::new(zend_value { arr }, IS_ARRAY_EX)
	}

	/// ZVAL_EMPTY_ARRAY()
	#[inline]
	pub const fn empty_array() -> Self {
		Self::new(zend_value { arr: (&raw const zend_empty_array).cast_mut() }, IS_ARRAY)
	}

	/// ZVAL_OBJ()
	#[inline]
	pub const fn object(obj: *mut zend_object) -> Self {
		Self::new(zend_value { obj }, IS_OBJECT_EX)
	}

	/// ZVAL_COPY_VALUE(). The previous value is not released and u2 is not touched, thus this
	/// is not the same as a plain assignment.
	#[inline]
	pub fn set(&mut self, zv: Self) {
		self.value = zv.value;
		self.u1.type_info = unsafe { zv.u1.type_info };
	}
}

/* Reading zvals. The type is always checked: These combine `Z_TYPE_P(zv) == IS_LONG` with
 * Z_LVAL_P(zv). A reference is not followed implicitly. */

impl zval {
	/// Z_TYPE()
	#[inline]
	const fn type_tag(&self) -> u32 {
		unsafe { self.u1.v.type_ as u32 }
	}

	#[inline]
	pub const fn is_null(&self) -> bool {
		self.type_tag() == IS_NULL
	}

	#[inline]
	pub const fn is_array(&self) -> bool {
		self.type_tag() == IS_ARRAY
	}

	/// Z_LVAL()
	#[inline]
	pub const fn as_long(&self) -> Option<zend_long> {
		if self.type_tag() == IS_LONG { Some(unsafe { self.value.lval }) } else { None }
	}

	/// Z_DVAL()
	#[inline]
	pub const fn as_double(&self) -> Option<f64> {
		if self.type_tag() == IS_DOUBLE { Some(unsafe { self.value.dval }) } else { None }
	}

	/// Z_STR()
	#[inline]
	pub const fn as_string(&self) -> Option<*mut zend_string> {
		if self.type_tag() == IS_STRING { Some(unsafe { self.value.str_ }) } else { None }
	}

	/// Z_ARRVAL()
	#[inline]
	pub const fn as_array(&self) -> Option<*mut zend_array> {
		if self.type_tag() == IS_ARRAY { Some(unsafe { self.value.arr }) } else { None }
	}

	/// Z_OBJ()
	#[inline]
	pub const fn as_object(&self) -> Option<*mut zend_object> {
		if self.type_tag() == IS_OBJECT { Some(unsafe { self.value.obj }) } else { None }
	}

	/// ZVAL_DEREF()
	#[inline]
	pub unsafe fn deref(&self) -> &Self {
		if self.type_tag() == IS_REFERENCE { &(*self.value.ref_).val } else { self }
	}
}
