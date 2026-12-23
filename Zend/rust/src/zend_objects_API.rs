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
use core::ffi::c_void;

#[inline(always)]
pub fn zend_get_std_object_handlers() -> *const zend_object_handlers {
	&raw const std_object_handlers
}

#[inline(always)]
pub unsafe fn zend_object_properties_size(ce: *const zend_class_entry) -> usize {
	/* Unsigned arithmetic in C: -1 for a class without properties is intended to wrap,
	 * because zend_object already contains space for a single property. */
	let included = if ((*ce).ce_flags & ZEND_ACC_USE_GUARDS) != 0 { 0 } else { 1 };

	size_of::<zval>().wrapping_mul(((*ce).default_properties_count - included) as usize)
}

/// Allocates object type and zeros it, but not the standard zend_object and properties.
/// Standard object MUST be initialized using zend_object_std_init().
/// Properties MUST be initialized using object_properties_init().
#[inline(always)]
pub unsafe fn zend_object_alloc(obj_size: usize, ce: *const zend_class_entry) -> *mut c_void {
	let obj: *mut c_void = emalloc!(obj_size.wrapping_add(zend_object_properties_size(ce)));
	core::ptr::write_bytes(obj.cast::<u8>(), 0, obj_size - size_of::<zend_object>());
	obj
}

#[inline(always)]
pub unsafe fn zend_object_release(obj: *mut zend_object) {
	if (*obj).gc.del_ref() == 0 {
		zend_objects_store_del(obj);
	} else if (*obj).gc.may_leak() {
		gc_possible_root(obj.cast());
	}
}
