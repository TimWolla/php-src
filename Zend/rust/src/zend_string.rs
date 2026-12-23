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

#[inline(always)]
pub unsafe fn ZSTR_VAL(s: *const zend_string) -> *mut c_char {
	/* Derived from the pointer to the entire string to be allowed to access all of it. */
	s.cast_mut()
		.byte_add(core::mem::offset_of!(zend_string, val))
		.cast()
}

#[inline(always)]
pub unsafe fn ZSTR_LEN(s: *const zend_string) -> usize {
	(*s).len
}

#[inline(always)]
pub unsafe fn ZSTR_IS_INTERNED(s: *const zend_string) -> bool {
	(GC_FLAGS(s) & IS_STR_INTERNED) != 0
}

#[inline(always)]
const fn ZEND_MM_ALIGNED_SIZE(size: usize) -> usize {
	const ALIGNMENT: usize = PHP_RUST_ZEND_MM_ALIGNMENT as usize;

	(size + ALIGNMENT - 1) & !(ALIGNMENT - 1)
}

#[inline(always)]
unsafe fn init_header(s: *mut zend_string, len: usize, persistent: bool) {
	(*s).gc.refcount = 1;
	(*s).gc.u.type_info =
		GC_STRING | ((if persistent { IS_STR_PERSISTENT } else { 0 }) << GC_FLAGS_SHIFT);
	(*s).h = 0;
	(*s).len = len;
}

#[inline(always)]
pub unsafe fn zend_string_alloc(len: usize, persistent: bool) -> *mut zend_string {
	/* zend_long bounds the length for all callers, thus this cannot overflow. */
	let size = ZEND_MM_ALIGNED_SIZE(core::mem::offset_of!(zend_string, val) + len + 1);
	let ret: *mut zend_string = if persistent {
		zend_mm_call!(__zend_malloc(size))
	} else {
		emalloc!(size)
	}
	.cast();

	init_header(ret, len, persistent);

	ret
}

/// Only the non-persistent variant with l == 0 is required so far.
#[inline(always)]
pub unsafe fn zend_string_safe_alloc(n: usize, m: usize) -> *mut zend_string {
	let header = ZEND_MM_ALIGNED_SIZE(core::mem::offset_of!(zend_string, val) + 1);
	let ret: *mut zend_string = safe_emalloc!(n, m, header).cast();

	init_header(ret, n * m, false);

	ret
}

#[inline(always)]
pub unsafe fn zend_string_init(
	str: *const c_char,
	len: usize,
	persistent: bool,
) -> *mut zend_string {
	let ret = zend_string_alloc(len, persistent);

	core::ptr::copy_nonoverlapping(str, ZSTR_VAL(ret), len);
	*ZSTR_VAL(ret).add(len) = 0;

	ret
}

#[inline(always)]
pub unsafe fn zend_string_copy(s: *mut zend_string) -> *mut zend_string {
	if !ZSTR_IS_INTERNED(s) {
		GC_ADDREF(s);
	}
	s
}

#[inline(always)]
pub unsafe fn zend_string_efree(s: *mut zend_string) {
	ZEND_ASSERT!(!ZSTR_IS_INTERNED(s));
	ZEND_ASSERT!(GC_REFCOUNT(s) <= 1);
	ZEND_ASSERT!((GC_FLAGS(s) & IS_STR_PERSISTENT) == 0);
	efree!(s);
}

#[inline(always)]
pub unsafe fn zend_string_release_ex(s: *mut zend_string, persistent: bool) {
	if !ZSTR_IS_INTERNED(s) && GC_DELREF(s) == 0 {
		ZEND_ASSERT!(((GC_FLAGS(s) & IS_STR_PERSISTENT) != 0) == persistent);
		pefree!(s, persistent);
	}
}
