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

use crate::php_random::*;
use crate::random::range as php_random_range;
use core::ffi::c_void;
use zend::*;

/// # Safety
/// `object` must be an instance of the class that `method` belongs to.
unsafe fn generate_user(object: ZObj, method: ZMethod) -> ZResult<php_random_result> {
	let mut result: u64 = 0;
	let mut size: usize;

	let retval = unsafe { method.call(object) }?;

	let Some(zstr) = retval.deref_str() else {
		unreachable!("The return type of Random\\Engine::generate() is enforced");
	};
	let bytes = zstr.as_bytes();

	/* Store generated size in a state */
	size = bytes.len();

	/* Guard for over 64-bit results */
	if size > size_of::<u64>() {
		size = size_of::<u64>();
	}

	if size > 0 {
		/* Endianness safe copy */
		for i in 0..size {
			result += (bytes[i] as u64) << (8 * i);
		}
	} else {
		return Err(throw_error(BrokenRandomEngineError(), c"A random engine must return a non-empty string"));
	}

	Ok(php_random_result { size, result })
}

/* This does not make use of the Algo trait: The method is able to call back into the engine
 * while it is running, thus there must not be a mutable reference to the state. */

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	let result = unsafe {
		let s = *state.cast::<php_random_status_state_user>();
		generate_user(ZObj::from_ptr(s.object), ZMethod::from_ptr(s.generate_method))
	};

	result.unwrap_or(php_random_result { size: size_of::<u64>(), result: 0 })
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	let engine = php_random_algo_with_state { algo: &raw const php_random_algo_user, state };

	php_random_range(unsafe { Engine::from_raw(engine) }, min, max)
}

#[unsafe(no_mangle)]
pub static php_random_algo_user: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_user>(),
	generate: Some(generate),
	range: Some(range),
	serialize: None,
	unserialize: None,
};
