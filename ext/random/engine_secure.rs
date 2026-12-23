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
   | Authors: Sammy Kaye Powers <me@sammyk.me>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   +----------------------------------------------------------------------+
*/

use crate::php_random_csprng::*;
use core::ffi::c_void;
use zend::*;

unsafe extern "C" fn generate(_state: *mut c_void) -> php_random_result {
	let mut r: zend_ulong = 0;

	php_random_bytes_throw((&raw mut r).cast(), size_of_val(&r));

	php_random_result {
		size: size_of::<zend_ulong>(),
		result: r as u64,
	}
}

unsafe extern "C" fn range(_state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	let mut result: zend_long = 0;

	php_random_int_throw(min, max, &mut result);

	result
}

#[unsafe(no_mangle)]
pub static php_random_algo_secure: php_random_algo = php_random_algo {
	state_size: 0,
	generate: Some(generate),
	range: Some(range),
	serialize: None,
	unserialize: None,
};
