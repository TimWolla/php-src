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
   | Authors: Arnaud Le Blanc <arnaud.lb@gmail.com>                       |
   |          Tim Düsterhus <timwolla@php.net>                            |
   +----------------------------------------------------------------------+
*/

use crate::bindings::*;
use crate::csprng;
use crate::engine_xoshiro256starstar::{generate_state, seed256};
use crate::random::generate_fallback_seed_ex;
use core::ffi::c_void;
use core::mem::MaybeUninit;
use zend::*;

const _: () = assert!(
	size_of::<zend_random_bytes_insecure_state>() >= size_of::<php_random_bytes_insecure_state_for_zend>()
);

/* This is called by ZendMM and must not allocate. There might not be a request yet, thus this
 * cannot use anything that requires a `Php`. */
fn bytes_insecure(state: &mut php_random_bytes_insecure_state_for_zend, bytes: &mut [MaybeUninit<u8>]) {
	if !state.initialized {
		let mut t: [u64; 4];
		let mut fallback_state = php_random_fallback_seed_state {
			initialized: false,
			seed: [0; 20],
		};

		loop {
			/* Skip the CSPRNG if it has already failed */
			let random = if fallback_state.initialized { None } else {
				csprng::value()
					.inspect_err(|error| {
						if cfg!(zend_debug) {
							error.with_message(|errstr| unsafe {
								for part in [c"php_random_bytes_ex: Failed to generate a random seed: ", errstr, c"\n"] {
									write(2, part.as_ptr().cast(), part.count_bytes());
								}
							});
						}
					})
					.ok()
			};
			t = random.unwrap_or_else(|| core::array::from_fn(|_| generate_fallback_seed_ex(&mut fallback_state)));
			if t != [0; 4] {
				break;
			}
		}

		seed256(&mut state.xoshiro256starstar_state, t);
		state.initialized = true;
	}

	for chunk in bytes.chunks_mut(8) {
		let result = generate_state(&mut state.xoshiro256starstar_state);
		for (dest, byte) in chunk.iter_mut().zip(result.to_ne_bytes()) {
			dest.write(byte);
		}
	}
}

/* The C API */

assert_matches_header!(php_random_bytes_insecure_for_zend);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bytes_insecure_for_zend(
	opaque_state: *mut zend_random_bytes_insecure_state,
	bytes: *mut c_void,
	size: usize,
) {
	unsafe { bytes_insecure(&mut *opaque_state.cast(), bytes_from_raw_mut(bytes, size)) };
}
