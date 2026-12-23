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
   | Author: Go Kudo <zeriyoshi@php.net>                                  |
   +----------------------------------------------------------------------+
*/

use core::ffi::c_void;
use zend::*;

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	let s = state.cast::<php_random_status_state_user>();
	let mut result: u64 = 0;
	let mut size: usize;
	let mut retval = zval_uninit();

	zend_call_known_instance_method_with_0_params((*s).generate_method, (*s).object, &mut retval);

	if !EG!(exception).is_null() {
		return php_random_result {
			size: size_of::<u64>(),
			result: 0,
		};
	}

	let zstr = if Z_ISREF_P(&retval) {
		Z_STR_P(Z_REFVAL_P(&retval))
	} else {
		Z_STR_P(&retval)
	};

	/* Store generated size in a state */
	size = ZSTR_LEN(zstr);

	/* Guard for over 64-bit results */
	if size > size_of::<u64>() {
		size = size_of::<u64>();
	}

	if size > 0 {
		/* Endianness safe copy */
		for i in 0..size {
			result += (*ZSTR_VAL(zstr).add(i) as u8 as u64) << (8 * i);
		}
	} else {
		zend_throw_error(random_ce_Random_BrokenRandomEngineError, c"A random engine must return a non-empty string".as_ptr());
		zval_ptr_dtor(&mut retval);
		return php_random_result {
			size: size_of::<u64>(),
			result: 0,
		};
	}

	zval_ptr_dtor(&mut retval);

	php_random_result { size, result }
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	php_random_range(
		php_random_algo_with_state {
			algo: &raw const php_random_algo_user,
			state,
		},
		min,
		max,
	)
}

#[unsafe(no_mangle)]
pub static php_random_algo_user: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_user>(),
	generate: Some(generate),
	range: Some(range),
	serialize: None,
	unserialize: None,
};
