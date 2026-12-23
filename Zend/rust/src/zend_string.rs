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

impl zend_string {
	/// ZSTR_VAL(). This takes a pointer, because the string extends past the struct: The
	/// result needs to be allowed to access all of it.
	#[inline(always)]
	pub unsafe fn val(this: *const Self) -> *mut c_char {
		this.cast_mut()
			.byte_add(core::mem::offset_of!(Self, val))
			.cast()
	}

	/// ZSTR_IS_INTERNED()
	#[inline(always)]
	pub fn is_interned(&self) -> bool {
		(self.gc.flags() & IS_STR_INTERNED) != 0
	}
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
	let size = (core::mem::offset_of!(zend_string, val) + len + 1).next_multiple_of(PHP_RUST_ZEND_MM_ALIGNMENT as usize);
	let ret: *mut zend_string = if persistent {
		zend_mm_call!(__zend_malloc(size))
	} else {
		emalloc!(size)
	}
	.cast();

	init_header(ret, len, persistent);

	ret
}

#[inline(always)]
pub unsafe fn zend_string_copy(s: *mut zend_string) -> *mut zend_string {
	if !(*s).is_interned() {
		(*s).gc.add_ref();
	}
	s
}

#[inline(always)]
pub unsafe fn zend_string_efree(s: *mut zend_string) {
	debug_assert!(!(*s).is_interned());
	debug_assert!((*s).gc.refcount <= 1);
	debug_assert!(((*s).gc.flags() & IS_STR_PERSISTENT) == 0);
	efree!(s);
}

#[inline(always)]
pub unsafe fn zend_string_release_ex(s: *mut zend_string, persistent: bool) {
	if !(*s).is_interned() && (*s).gc.del_ref() == 0 {
		debug_assert!((((*s).gc.flags() & IS_STR_PERSISTENT) != 0) == persistent);
		pefree!(s, persistent);
	}
}
