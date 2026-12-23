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
use core::ffi::{c_char, c_void};
use core::ptr::null_mut;

impl zend_execute_data {
	/// ZEND_NUM_ARGS()
	#[inline(always)]
	pub fn num_args(&self) -> u32 {
		unsafe { self.This.u2.num_args }
	}

	/// ZEND_CALL_ARG(), arguments are numbered starting at 1. This takes a pointer, because
	/// the arguments are located behind the struct.
	#[inline(always)]
	pub unsafe fn arg(this: *mut Self, n: u32) -> *mut zval {
		let frame_slot = size_of::<Self>().div_ceil(size_of::<zval>());

		this.cast::<zval>().add(frame_slot + n as usize - 1)
	}

	/// Z_OBJ_P(ZEND_THIS), must only be used in a non-static method.
	#[inline(always)]
	pub unsafe fn this_object(&self) -> *mut zend_object {
		self.This.value.obj
	}
}

#[inline(always)]
pub unsafe fn instanceof_function(
	instance_ce: *const zend_class_entry,
	ce: *const zend_class_entry,
) -> bool {
	instance_ce == ce || instanceof_function_slow(instance_ce, ce)
}

#[inline(always)]
pub unsafe fn zend_call_known_instance_method_with_0_params(
	func: *mut zend_function,
	this_ptr: *mut zend_object,
	retval_ptr: *mut zval,
) {
	zend_call_known_function_ex(func, this_ptr, (*this_ptr).ce, retval_ptr, 0, null_mut(), null_mut(), 0);
}

#[inline(always)]
pub unsafe fn zend_hash_num_elements(ht: *const HashTable) -> u32 {
	(*ht).nNumOfElements
}

#[inline(always)]
pub unsafe fn zend_hash_str_find_ptr(
	ht: *const HashTable,
	str: *const c_char,
	len: usize,
) -> *mut c_void {
	let zv = zend_hash_str_find(ht, str, len);
	if zv.is_null() { null_mut() } else { (*zv).value.ptr }
}
