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
   | Based on code from: Melissa O'Neill <oneill@pcg-random.org>          |
   +----------------------------------------------------------------------+
*/

use crate::php_random::*;
use crate::php_random_csprng::*;
use crate::php_random_uint128::*;
use core::ffi::c_void;
use core::ptr::null_mut;
use zend::*;

#[inline(always)]
unsafe fn step(s: *mut php_random_status_state_pcgoneseq128xslrr64) {
	(*s).state = php_random_uint128_t::from_u128(php_random_uint128_add(
		php_random_uint128_multiply((*s).state.to_u128(), php_random_uint128_constant(2549297995355413924, 4865540595714422341)),
		php_random_uint128_constant(6364136223846793005, 1442695040888963407),
	));
}

assert_matches_header!(
	php_random_pcgoneseq128xslrr64_seed128,
	php_random_pcgoneseq128xslrr64_advance,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_pcgoneseq128xslrr64_seed128(
	s: *mut php_random_status_state_pcgoneseq128xslrr64,
	seed: php_random_uint128_t,
) {
	(*s).state = php_random_uint128_t::from_u128(php_random_uint128_constant(0, 0));
	step(s);
	(*s).state = php_random_uint128_t::from_u128(php_random_uint128_add((*s).state.to_u128(), seed.to_u128()));
	step(s);
}

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	let s = state.cast::<php_random_status_state_pcgoneseq128xslrr64>();

	step(s);

	php_random_result {
		size: size_of::<u64>(),
		result: php_random_pcgoneseq128xslrr64_rotr64((*s).state.to_u128()),
	}
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	php_random_range(
		php_random_algo_with_state {
			algo: &raw const php_random_algo_pcgoneseq128xslrr64,
			state,
		},
		min,
		max,
	)
}

unsafe extern "C" fn serialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_pcgoneseq128xslrr64>();
	let mut u: u64;
	let mut z = zval_uninit();

	u = php_random_uint128_hi((*s).state.to_u128());
	ZVAL_STR(&mut z, php_random_bin2hex_le((&raw const u).cast(), size_of::<u64>()));
	zend_hash_next_index_insert(data, &mut z);

	u = php_random_uint128_lo((*s).state.to_u128());
	ZVAL_STR(&mut z, php_random_bin2hex_le((&raw const u).cast(), size_of::<u64>()));
	zend_hash_next_index_insert(data, &mut z);

	true
}

unsafe extern "C" fn unserialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_pcgoneseq128xslrr64>();
	let mut u: [u64; 2] = [0; 2];

	/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
	if zend_hash_num_elements(data) != 2 {
		return false;
	}

	for i in 0..2 {
		let t = zend_hash_index_find(data, i as zend_ulong);
		if t.is_null() || Z_TYPE_P(t) != IS_STRING || Z_STRLEN_P(t) != (2 * size_of::<u64>()) {
			return false;
		}
		if !php_random_hex2bin_le(Z_STR_P(t), (&raw mut u[i]).cast()) {
			return false;
		}
	}
	(*s).state = php_random_uint128_t::from_u128(php_random_uint128_constant(u[0], u[1]));

	true
}

#[unsafe(no_mangle)]
pub static php_random_algo_pcgoneseq128xslrr64: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_pcgoneseq128xslrr64>(),
	generate: Some(generate),
	range: Some(range),
	serialize: Some(serialize),
	unserialize: Some(unserialize),
};

/* {{{ php_random_pcgoneseq128xslrr64_advance */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_pcgoneseq128xslrr64_advance(
	state: *mut php_random_status_state_pcgoneseq128xslrr64,
	mut advance: u64,
) {
	let mut cur_mult = php_random_uint128_constant(2549297995355413924, 4865540595714422341);
	let mut cur_plus = php_random_uint128_constant(6364136223846793005, 1442695040888963407);
	let mut acc_mult = php_random_uint128_constant(0, 1);
	let mut acc_plus = php_random_uint128_constant(0, 0);

	while advance > 0 {
		if (advance & 1) != 0 {
			acc_mult = php_random_uint128_multiply(acc_mult, cur_mult);
			acc_plus = php_random_uint128_add(php_random_uint128_multiply(acc_plus, cur_mult), cur_plus);
		}
		cur_plus = php_random_uint128_multiply(php_random_uint128_add(cur_mult, php_random_uint128_constant(0, 1)), cur_plus);
		cur_mult = php_random_uint128_multiply(cur_mult, cur_mult);
		advance /= 2;
	}

	(*state).state = php_random_uint128_t::from_u128(php_random_uint128_add(
		php_random_uint128_multiply(acc_mult, (*state).state.to_u128()),
		acc_plus,
	));
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::__construct */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_PcgOneseq128XslRr64___construct(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_pcgoneseq128xslrr64 = engine.state.cast();
	let mut str_seed: *mut zend_string = null_mut();
	let mut int_seed: zend_long = 0;
	let mut seed_is_null = true;

	ZEND_PARSE_PARAMETERS!(execute_data, 0, 1, {
		Z_PARAM_OPTIONAL();
		Z_PARAM_STR_OR_LONG_OR_NULL(&mut str_seed, &mut int_seed, &mut seed_is_null);
	});

	if seed_is_null {
		let mut s = php_random_uint128_t::from_u128(0);

		if php_random_bytes_throw((&raw mut s).cast(), size_of_val(&s)) == FAILURE {
			zend_throw_exception(random_ce_Random_RandomException, c"Failed to generate a random seed".as_ptr(), 0);
			RETURN_THROWS!();
		}

		php_random_pcgoneseq128xslrr64_seed128(state, s);
	} else {
		if !str_seed.is_null() {
			/* char (byte: 8 bit) * 16 = 128 bits */
			if ZSTR_LEN(str_seed) == 16 {
				let mut t: [u64; 2] = [0; 2];

				/* Endianness safe copy */
				for i in 0..2 {
					t[i] = 0;
					for j in 0..8 {
						t[i] += (*ZSTR_VAL(str_seed).add((i * 8) + j) as u8 as u64) << (j * 8);
					}
				}

				php_random_pcgoneseq128xslrr64_seed128(state, php_random_uint128_t::from_u128(php_random_uint128_constant(t[0], t[1])));
			} else {
				zend_argument_value_error(1, c"must be a 16 byte (128 bit) string".as_ptr());
				RETURN_THROWS!();
			}
		} else {
			php_random_pcgoneseq128xslrr64_seed128(state, php_random_uint128_t::from_u128(php_random_uint128_constant(0, int_seed as u64)));
		}
	}
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::jump() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_PcgOneseq128XslRr64_jump(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_pcgoneseq128xslrr64 = engine.state.cast();
	let mut advance: zend_long = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_LONG(&mut advance);
	});

	if advance < 0 {
		zend_argument_value_error(1, c"must be greater than or equal to 0".as_ptr());
		RETURN_THROWS!();
	}

	php_random_pcgoneseq128xslrr64_advance(state, advance as u64);
}
/* }}} */
