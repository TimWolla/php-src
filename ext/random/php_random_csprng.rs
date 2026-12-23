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
   | Authors: Tim Düsterhus <timwolla@php.net>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   +----------------------------------------------------------------------+
*/

//! Inline functions of php_random_csprng.h.

use core::ffi::c_void;
use zend::*;

pub unsafe fn php_random_bytes_throw(bytes: *mut c_void, size: usize) -> zend_result {
	php_random_bytes(bytes, size, true)
}

pub unsafe fn php_random_bytes_silent(bytes: *mut c_void, size: usize) -> zend_result {
	php_random_bytes(bytes, size, false)
}

pub unsafe fn php_random_int_throw(
	min: zend_long,
	max: zend_long,
	result: *mut zend_long,
) -> zend_result {
	php_random_int(min, max, result, true)
}
