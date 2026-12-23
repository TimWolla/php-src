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

use crate::php_random::*;
use core::ffi::{c_char, c_void};
use core::mem::MaybeUninit;
use zend::*;

const _: () = assert!(
	size_of::<zend_random_bytes_insecure_state>() >= size_of::<php_random_bytes_insecure_state_for_zend>()
);

assert_matches_header!(php_random_bytes_insecure_for_zend);

/* This is called by ZendMM and must not allocate. */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bytes_insecure_for_zend(
	opaque_state: *mut zend_random_bytes_insecure_state,
	mut bytes: *mut c_void,
	mut size: usize,
) {
	let state = opaque_state.cast::<php_random_bytes_insecure_state_for_zend>();

	if !(*state).initialized {
		let mut t: [u64; 4] = [0; 4];
		let mut fallback_state = php_random_fallback_seed_state {
			initialized: false,
			seed: [0; 20],
		};

		loop {
			/* Skip the CSPRNG if it has already failed */
			let mut fallback = fallback_state.initialized;
			if !fallback {
				let mut errstr = MaybeUninit::<[c_char; 128]>::uninit();
				if php_random_bytes_ex((&raw mut t).cast(), size_of_val(&t), errstr.as_mut_ptr().cast(), size_of_val(&errstr)) == FAILURE {
					#[cfg(zend_debug)]
					{
						let msg = c"php_random_bytes_ex: Failed to generate a random seed: ";
						write(2, msg.as_ptr().cast(), msg.count_bytes());
						write(2, errstr.as_ptr().cast(), core::ffi::CStr::from_ptr(errstr.as_ptr().cast()).count_bytes());
						write(2, c"\n".as_ptr().cast(), 1);
					}
					fallback = true;
				}
			}
			if fallback {
				t[0] = php_random_generate_fallback_seed_ex(&mut fallback_state);
				t[1] = php_random_generate_fallback_seed_ex(&mut fallback_state);
				t[2] = php_random_generate_fallback_seed_ex(&mut fallback_state);
				t[3] = php_random_generate_fallback_seed_ex(&mut fallback_state);
			}
			if !(t[0] == 0 && t[1] == 0 && t[2] == 0 && t[3] == 0) {
				break;
			}
		}

		php_random_xoshiro256starstar_seed256(&mut (*state).xoshiro256starstar_state, t[0], t[1], t[2], t[3]);
		(*state).initialized = true;
	}

	while size > 0 {
		let result = algo_generate(php_random_algo_with_state {
			algo: &raw const php_random_algo_xoshiro256starstar,
			state: (&raw mut (*state).xoshiro256starstar_state).cast(),
		});
		ZEND_ASSERT!(result.size == 8 && size_of_val(&result.result) == 8);
		let chunk_size = core::cmp::min(size, 8);
		core::ptr::copy_nonoverlapping((&raw const result.result).cast::<u8>(), bytes.cast(), chunk_size);
		bytes = bytes.byte_add(chunk_size);
		size -= chunk_size;
	}
}
