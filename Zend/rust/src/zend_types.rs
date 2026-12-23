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

use crate::*;
use core::ffi::c_char;

pub const SIZEOF_ZEND_LONG: usize = size_of::<zend_long>();
pub const ZEND_ULONG_MAX: zend_ulong = zend_ulong::MAX;

/* Reference counting. The header is always the first member of a refcounted struct. */

#[inline(always)]
pub unsafe fn GC_ADDREF<T>(p: *mut T) -> u32 {
	let gc = p.cast::<zend_refcounted_h>();
	(*gc).refcount += 1;
	(*gc).refcount
}

#[inline(always)]
pub unsafe fn GC_DELREF<T>(p: *mut T) -> u32 {
	let gc = p.cast::<zend_refcounted_h>();
	ZEND_ASSERT!((*gc).refcount > 0);
	(*gc).refcount -= 1;
	(*gc).refcount
}

#[inline(always)]
pub unsafe fn GC_REFCOUNT<T>(p: *const T) -> u32 {
	(*p.cast::<zend_refcounted_h>()).refcount
}

#[inline(always)]
pub unsafe fn GC_TYPE_INFO<T>(p: *const T) -> u32 {
	(*p.cast::<zend_refcounted_h>()).u.type_info
}

#[inline(always)]
pub unsafe fn GC_FLAGS<T>(p: *const T) -> u32 {
	(GC_TYPE_INFO(p) & GC_FLAGS_MASK) >> GC_FLAGS_SHIFT
}

#[inline(always)]
pub unsafe fn GC_MAY_LEAK<T>(p: *const T) -> bool {
	(GC_TYPE_INFO(p) & (GC_INFO_MASK | (GC_NOT_COLLECTABLE << GC_FLAGS_SHIFT))) == 0
}

/* Reading zvals */

#[inline(always)]
pub unsafe fn Z_TYPE_INFO_P(z: *const zval) -> u32 {
	(*z).u1.type_info
}

#[inline(always)]
pub unsafe fn Z_TYPE_P(z: *const zval) -> u32 {
	(*z).u1.v.type_ as u32
}

#[inline(always)]
pub unsafe fn Z_ISREF_P(z: *const zval) -> bool {
	Z_TYPE_P(z) == IS_REFERENCE
}

#[inline(always)]
pub unsafe fn Z_REFVAL_P(z: *const zval) -> *mut zval {
	&raw mut (*(*z).value.ref_).val
}

#[inline(always)]
pub unsafe fn Z_LVAL_P(z: *const zval) -> zend_long {
	(*z).value.lval
}

#[inline(always)]
pub unsafe fn Z_DVAL_P(z: *const zval) -> f64 {
	(*z).value.dval
}

#[inline(always)]
pub unsafe fn Z_STR_P(z: *const zval) -> *mut zend_string {
	(*z).value.str_
}

#[inline(always)]
pub unsafe fn Z_STRVAL_P(z: *const zval) -> *mut c_char {
	ZSTR_VAL(Z_STR_P(z))
}

#[inline(always)]
pub unsafe fn Z_STRLEN_P(z: *const zval) -> usize {
	ZSTR_LEN(Z_STR_P(z))
}

#[inline(always)]
pub unsafe fn Z_ARRVAL_P(z: *const zval) -> *mut zend_array {
	(*z).value.arr
}

#[inline(always)]
pub unsafe fn Z_OBJ_P(z: *const zval) -> *mut zend_object {
	(*z).value.obj
}

#[inline(always)]
pub unsafe fn Z_OBJCE_P(z: *const zval) -> *mut zend_class_entry {
	(*Z_OBJ_P(z)).ce
}

#[inline(always)]
pub unsafe fn Z_PTR_P(z: *const zval) -> *mut core::ffi::c_void {
	(*z).value.ptr
}

/* Writing zvals. Neither of these touches u2, just like in C. */

/// A zval on the stack that is going to be initialized by one of the ZVAL_*() functions.
#[inline(always)]
pub const fn zval_uninit() -> zval {
	/* All-zero is IS_UNDEF. */
	unsafe { core::mem::zeroed() }
}

#[inline(always)]
pub unsafe fn ZVAL_LONG(z: *mut zval, l: zend_long) {
	(*z).value.lval = l;
	(*z).u1.type_info = IS_LONG;
}

#[inline(always)]
pub unsafe fn ZVAL_DOUBLE(z: *mut zval, d: f64) {
	(*z).value.dval = d;
	(*z).u1.type_info = IS_DOUBLE;
}

#[inline(always)]
pub unsafe fn ZVAL_STR(z: *mut zval, s: *mut zend_string) {
	(*z).value.str_ = s;
	/* interned strings support */
	(*z).u1.type_info = if ZSTR_IS_INTERNED(s) {
		IS_INTERNED_STRING_EX
	} else {
		IS_STRING_EX
	};
}

#[inline(always)]
pub unsafe fn ZVAL_NEW_STR(z: *mut zval, s: *mut zend_string) {
	(*z).value.str_ = s;
	(*z).u1.type_info = IS_STRING_EX;
}

#[inline(always)]
pub unsafe fn ZVAL_STR_COPY(z: *mut zval, s: *mut zend_string) {
	ZVAL_STR(z, zend_string_copy(s));
}

#[inline(always)]
pub unsafe fn ZVAL_STRINGL(z: *mut zval, s: *const c_char, l: usize) {
	ZVAL_NEW_STR(z, zend_string_init(s, l, false));
}

#[inline(always)]
pub unsafe fn ZVAL_ARR(z: *mut zval, a: *mut zend_array) {
	(*z).value.arr = a;
	(*z).u1.type_info = IS_ARRAY_EX;
}

#[inline(always)]
pub unsafe fn ZVAL_EMPTY_ARRAY(z: *mut zval) {
	(*z).value.arr = (&raw const zend_empty_array).cast_mut();
	(*z).u1.type_info = IS_ARRAY;
}

#[inline(always)]
pub unsafe fn ZVAL_COPY_VALUE(z: *mut zval, v: *const zval) {
	(*z).value = (*v).value;
	(*z).u1.type_info = (*v).u1.type_info;
}

#[inline(always)]
pub unsafe fn ZVAL_COPY(z: *mut zval, v: *const zval) {
	ZVAL_COPY_VALUE(z, v);
	if (Z_TYPE_INFO_P(v) & Z_TYPE_FLAGS_MASK) != 0 {
		GC_ADDREF((*v).value.counted);
	}
}
