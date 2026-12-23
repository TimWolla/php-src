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
   |                                                                      |
   | Based on code from: David Blackman                                   |
   |                     Sebastiano Vigna <vigna@acm.org>                 |
   +----------------------------------------------------------------------+
*/

use crate::php_random::*;
use crate::php_random_csprng::*;
use core::ffi::c_void;
use core::ptr::null_mut;
use zend::*;

#[inline(always)]
fn splitmix64(seed: &mut u64) -> u64 {
	let mut r: u64;

	*seed = seed.wrapping_add(0x9e3779b97f4a7c15);
	r = *seed;
	r = (r ^ (r >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
	r = (r ^ (r >> 27)).wrapping_mul(0x94d049bb133111eb);
	r ^ (r >> 31)
}

#[inline(always)]
const fn rotl(x: u64, k: u32) -> u64 {
	x.rotate_left(k)
}

#[inline(always)]
fn generate_state(s: &mut php_random_status_state_xoshiro256starstar) -> u64 {
	let r = rotl(s.state[1].wrapping_mul(5), 7).wrapping_mul(9);
	let t = s.state[1] << 17;

	s.state[2] ^= s.state[0];
	s.state[3] ^= s.state[1];
	s.state[1] ^= s.state[2];
	s.state[0] ^= s.state[3];

	s.state[2] ^= t;

	s.state[3] = rotl(s.state[3], 45);

	r
}

fn jump(state: &mut php_random_status_state_xoshiro256starstar, jmp: &[u64; 4]) {
	let (mut s0, mut s1, mut s2, mut s3) = (0u64, 0u64, 0u64, 0u64);

	for i in 0..4 {
		for j in 0..64 {
			if (jmp[i] & 1 << j) != 0 {
				s0 ^= state.state[0];
				s1 ^= state.state[1];
				s2 ^= state.state[2];
				s3 ^= state.state[3];
			}

			generate_state(state);
		}
	}

	state.state[0] = s0;
	state.state[1] = s1;
	state.state[2] = s2;
	state.state[3] = s3;
}

assert_matches_header!(
	php_random_xoshiro256starstar_seed256,
	php_random_xoshiro256starstar_seed64,
	php_random_xoshiro256starstar_jump,
	php_random_xoshiro256starstar_jump_long,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_seed256(
	state: *mut php_random_status_state_xoshiro256starstar,
	s0: u64,
	s1: u64,
	s2: u64,
	s3: u64,
) {
	(*state).state[0] = s0;
	(*state).state[1] = s1;
	(*state).state[2] = s2;
	(*state).state[3] = s3;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_seed64(
	state: *mut php_random_status_state_xoshiro256starstar,
	mut seed: u64,
) {
	let mut s: [u64; 4] = [0; 4];

	s[0] = splitmix64(&mut seed);
	s[1] = splitmix64(&mut seed);
	s[2] = splitmix64(&mut seed);
	s[3] = splitmix64(&mut seed);

	php_random_xoshiro256starstar_seed256(state, s[0], s[1], s[2], s[3]);
}

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	php_random_result {
		size: size_of::<u64>(),
		result: generate_state(&mut *state.cast()),
	}
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	php_random_range(
		php_random_algo_with_state {
			algo: &raw const php_random_algo_xoshiro256starstar,
			state,
		},
		min,
		max,
	)
}

unsafe extern "C" fn serialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_xoshiro256starstar>();
	let mut t = zval_uninit();

	for i in 0..4 {
		ZVAL_STR(&mut t, php_random_bin2hex_le((&raw const (*s).state[i]).cast(), size_of::<u64>()));
		zend_hash_next_index_insert(data, &mut t);
	}

	true
}

unsafe extern "C" fn unserialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_xoshiro256starstar>();

	/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
	if zend_hash_num_elements(data) != 4 {
		return false;
	}

	for i in 0..4 {
		let t = zend_hash_index_find(data, i as zend_ulong);
		if t.is_null() || Z_TYPE_P(t) != IS_STRING || Z_STRLEN_P(t) != (2 * size_of::<u64>()) {
			return false;
		}
		if !php_random_hex2bin_le(Z_STR_P(t), (&raw mut (*s).state[i]).cast()) {
			return false;
		}
	}

	if (*s).state[0] == 0 && (*s).state[1] == 0 && (*s).state[2] == 0 && (*s).state[3] == 0 {
		return false;
	}

	true
}

#[unsafe(no_mangle)]
pub static php_random_algo_xoshiro256starstar: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_xoshiro256starstar>(),
	generate: Some(generate),
	range: Some(range),
	serialize: Some(serialize),
	unserialize: Some(unserialize),
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_jump(
	state: *mut php_random_status_state_xoshiro256starstar,
) {
	static jmp: [u64; 4] = [0x180ec6d33cfd0aba, 0xd5a61266f0c9392c, 0xa9582618e03fc9aa, 0x39abdc4529b1661c];
	jump(&mut *state, &jmp);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_jump_long(
	state: *mut php_random_status_state_xoshiro256starstar,
) {
	static jmp: [u64; 4] = [0x76e15d3efefdcbbf, 0xc5004e441c522fb3, 0x77710069854ee241, 0x39109bb02acbe635];
	jump(&mut *state, &jmp);
}

/* {{{ Random\Engine\Xoshiro256StarStar::jump() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Xoshiro256StarStar_jump(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_xoshiro256starstar = engine.state.cast();

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	php_random_xoshiro256starstar_jump(state);
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::jumpLong() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Xoshiro256StarStar_jumpLong(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_xoshiro256starstar = engine.state.cast();

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	php_random_xoshiro256starstar_jump_long(state);
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::__construct */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Xoshiro256StarStar___construct(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_xoshiro256starstar = engine.state.cast();
	let mut str_seed: *mut zend_string = null_mut();
	let mut int_seed: zend_long = 0;
	let mut seed_is_null = true;

	ZEND_PARSE_PARAMETERS!(execute_data, 0, 1, {
		Z_PARAM_OPTIONAL();
		Z_PARAM_STR_OR_LONG_OR_NULL(&mut str_seed, &mut int_seed, &mut seed_is_null);
	});

	if seed_is_null {
		let mut t: [u64; 4] = [0; 4];

		loop {
			if php_random_bytes_throw((&raw mut t).cast(), size_of_val(&t)) == FAILURE {
				zend_throw_exception(random_ce_Random_RandomException, c"Failed to generate a random seed".as_ptr(), 0);
				RETURN_THROWS!();
			}
			if !(t[0] == 0 && t[1] == 0 && t[2] == 0 && t[3] == 0) {
				break;
			}
		}

		php_random_xoshiro256starstar_seed256(state, t[0], t[1], t[2], t[3]);
	} else {
		if !str_seed.is_null() {
			/* char (byte: 8 bit) * 32 = 256 bits */
			if ZSTR_LEN(str_seed) == 32 {
				let mut t: [u64; 4] = [0; 4];

				/* Endianness safe copy */
				for i in 0..4 {
					t[i] = 0;
					for j in 0..8 {
						t[i] += (*ZSTR_VAL(str_seed).add((i * 8) + j) as u8 as u64) << (j * 8);
					}
				}

				if t[0] == 0 && t[1] == 0 && t[2] == 0 && t[3] == 0 {
					zend_argument_value_error(1, c"must not consist entirely of NUL bytes".as_ptr());
					RETURN_THROWS!();
				}

				php_random_xoshiro256starstar_seed256(state, t[0], t[1], t[2], t[3]);
			} else {
				zend_argument_value_error(1, c"must be a 32 byte (256 bit) string".as_ptr());
				RETURN_THROWS!();
			}
		} else {
			php_random_xoshiro256starstar_seed64(state, int_seed as u64);
		}
	}
}
/* }}} */
