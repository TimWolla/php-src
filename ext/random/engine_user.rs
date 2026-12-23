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

use crate::bindings::*;
use crate::php_random::*;
use crate::random::range as php_random_range;
use core::ffi::c_void;
use zend::*;

/// # Safety
/// `object` must be an instance of the class that `method` belongs to.
unsafe fn generate_user(php: Php, object: ZObj, method: ZMethod) -> ZResult<php_random_result> {
	let retval = unsafe { method.call(php, object) }?;

	let bytes = retval
		.deref_str()
		.expect("The return type of Random\\Engine::generate() is enforced")
		.as_bytes();

	if bytes.is_empty() {
		return Err(throw_error(php, BrokenRandomEngineError(), c"A random engine must return a non-empty string"));
	}

	/* Guard for over 64-bit results */
	let size = bytes.len().min(size_of::<u64>());
	let mut result = [0; size_of::<u64>()];
	result[..size].copy_from_slice(&bytes[..size]);

	Ok(php_random_result { size, result: u64::from_le_bytes(result) })
}

/* This does not make use of the Algo trait: The method is able to call back into the engine
 * while it is running, thus there must not be a mutable reference to the state. */

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	let result = unsafe {
		let s = *state.cast::<php_random_status_state_user>();
		generate_user(Php::assume(), ZObj::from_ptr(s.object), ZMethod::from_ptr(s.generate_method))
	};

	result.unwrap_or(php_random_result { size: size_of::<u64>(), result: 0 })
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	let engine = php_random_algo_with_state { algo: &raw const php_random_algo_user, state };

	php_random_range(unsafe { Engine::from_raw(Php::assume(), engine) }, min, max)
}

#[unsafe(no_mangle)]
pub static php_random_algo_user: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_user>(),
	generate: Some(generate),
	range: Some(range),
	serialize: None,
	unserialize: None,
};
