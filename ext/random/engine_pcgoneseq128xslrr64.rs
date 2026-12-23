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
use zend::php_random_status_state_pcgoneseq128xslrr64 as PcgOneseq128XslRr64;
use zend::*;

#[inline(always)]
fn step(s: &mut PcgOneseq128XslRr64) {
	s.state = php_random_uint128_t::from_u128(php_random_uint128_add(
		php_random_uint128_multiply(s.state.to_u128(), php_random_uint128_constant(2549297995355413924, 4865540595714422341)),
		php_random_uint128_constant(6364136223846793005, 1442695040888963407),
	));
}

fn seed128(s: &mut PcgOneseq128XslRr64, seed: u128) {
	s.state = php_random_uint128_t::from_u128(php_random_uint128_constant(0, 0));
	step(s);
	s.state = php_random_uint128_t::from_u128(php_random_uint128_add(s.state.to_u128(), seed));
	step(s);
}

/* SAFETY: The state is an integer and ALGO is defined for it below. */
unsafe impl Algo for PcgOneseq128XslRr64 {
	const ALGO: &'static php_random_algo = &php_random_algo_pcgoneseq128xslrr64;

	#[inline(always)]
	fn generate(&mut self) -> php_random_result {
		step(self);

		php_random_result {
			size: size_of::<u64>(),
			result: php_random_pcgoneseq128xslrr64_rotr64(self.state.to_u128()),
		}
	}
}

impl SerializableAlgo for PcgOneseq128XslRr64 {
	fn serialize(&self, data: &mut ZArrMut) -> bool {
		data.push(bin2hex_le(&php_random_uint128_hi(self.state.to_u128())));
		data.push(bin2hex_le(&php_random_uint128_lo(self.state.to_u128())));

		true
	}

	fn unserialize(&mut self, data: ZArr) -> bool {
		let mut u: [u64; 2] = [0; 2];

		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if data.len() != 2 {
			return false;
		}

		for i in 0..2 {
			let Some(t) = data.get_str(i as zend_ulong) else {
				return false;
			};
			if !hex2bin_le(t, &mut u[i]) {
				return false;
			}
		}
		self.state = php_random_uint128_t::from_u128(php_random_uint128_constant(u[0], u[1]));

		true
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_pcgoneseq128xslrr64: php_random_algo = php_random_algo_serializable_for::<PcgOneseq128XslRr64>();

/* {{{ php_random_pcgoneseq128xslrr64_advance */
fn advance(state: &mut PcgOneseq128XslRr64, mut advance: u64) {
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

	state.state = php_random_uint128_t::from_u128(php_random_uint128_add(
		php_random_uint128_multiply(acc_mult, state.state.to_u128()),
		acc_plus,
	));
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::__construct */
PHP_METHOD! {
	fn zim_Random_Engine_PcgOneseq128XslRr64___construct(this: EngineThis<PcgOneseq128XslRr64>, args: Args) -> () {
		let mut seed = None;

		PARSE_ARGS!(args, 0, 1, {
			Z_PARAM_OPTIONAL();
			Z_PARAM_STR_OR_LONG_OR_NULL(&mut seed);
		})?;

		let state = this.state();

		match seed {
			None => {
				let s = php_random_value_throw::<u128>()
					.map_err(|_| throw_exception(RandomException(), c"Failed to generate a random seed", 0))?;

				seed128(state, s);
			}
			Some(StrOrLong::Str(str_seed)) => {
				/* char (byte: 8 bit) * 16 = 128 bits */
				let Ok(bytes) = <&[u8; 16]>::try_from(str_seed.as_bytes()) else {
					return Err(argument_value_error(1, c"must be a 16 byte (128 bit) string"));
				};

				let mut t: [u64; 2] = [0; 2];

				/* Endianness safe copy */
				for i in 0..2 {
					for j in 0..8 {
						t[i] += (bytes[(i * 8) + j] as u64) << (j * 8);
					}
				}

				seed128(state, php_random_uint128_constant(t[0], t[1]));
			}
			Some(StrOrLong::Long(int_seed)) => seed128(state, php_random_uint128_constant(0, int_seed as u64)),
		}

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::jump() */
PHP_METHOD! {
	fn zim_Random_Engine_PcgOneseq128XslRr64_jump(this: EngineThis<PcgOneseq128XslRr64>, args: Args) -> () {
		let mut advance: zend_long = 0;

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_LONG(&mut advance);
		})?;

		if advance < 0 {
			return Err(argument_value_error(1, c"must be greater than or equal to 0"));
		}

		self::advance(this.state(), advance as u64);

		Ok(())
	}
}
/* }}} */

/* The C API */

assert_matches_header!(
	php_random_pcgoneseq128xslrr64_seed128,
	php_random_pcgoneseq128xslrr64_advance,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_pcgoneseq128xslrr64_seed128(s: *mut PcgOneseq128XslRr64, seed: php_random_uint128_t) {
	seed128(unsafe { &mut *s }, seed.to_u128());
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_pcgoneseq128xslrr64_advance(state: *mut PcgOneseq128XslRr64, advance: u64) {
	self::advance(unsafe { &mut *state }, advance);
}
