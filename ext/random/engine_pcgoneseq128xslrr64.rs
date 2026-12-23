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

use crate::bindings::*;
use crate::csprng;
use crate::php_random::*;
use crate::bindings::php_random_status_state_pcgoneseq128xslrr64 as PcgOneseq128XslRr64;
use zend::*;

/// php_random_uint128_t is the same as u128 if the C compiler supports __uint128_t and a struct
/// with two halves if it does not.
trait Uint128 {
	fn from_u128(num: u128) -> Self;
	fn to_u128(self) -> u128;
}

#[cfg(target_pointer_width = "64")]
impl Uint128 for php_random_uint128_t {
	fn from_u128(num: u128) -> Self {
		num
	}

	fn to_u128(self) -> u128 {
		self
	}
}

#[cfg(not(target_pointer_width = "64"))]
impl Uint128 for php_random_uint128_t {
	fn from_u128(num: u128) -> Self {
		Self { hi: (num >> 64) as u64, lo: num as u64 }
	}

	fn to_u128(self) -> u128 {
		from_halves([self.hi, self.lo])
	}
}

const fn from_halves([hi, lo]: [u64; 2]) -> u128 {
	(hi as u128) << 64 | lo as u128
}

const MULTIPLIER: u128 = from_halves([2549297995355413924, 4865540595714422341]);
const INCREMENT: u128 = from_halves([6364136223846793005, 1442695040888963407]);

const fn step(state: u128) -> u128 {
	state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT)
}

fn seed128(s: &mut PcgOneseq128XslRr64, seed: u128) {
	s.state = php_random_uint128_t::from_u128(step(step(0).wrapping_add(seed)));
}

/* SAFETY: The state is an integer and ALGO is defined for it below. */
unsafe impl Algo for PcgOneseq128XslRr64 {
	const ALGO: &'static php_random_algo = &php_random_algo_pcgoneseq128xslrr64;

	fn generate(&mut self, _php: Php) -> php_random_result {
		let state = step(self.state.to_u128());
		self.state = php_random_uint128_t::from_u128(state);

		/* XSL RR */
		let xored = (state >> 64) as u64 ^ state as u64;

		php_random_result {
			size: size_of::<u64>(),
			result: xored.rotate_right((state >> 122) as u32),
		}
	}
}

impl SerializableAlgo for PcgOneseq128XslRr64 {
	fn serialize(&self, php: Php, data: &mut ZArrMut) {
		let state = self.state.to_u128();

		data.push(bin2hex_le(php, &((state >> 64) as u64)));
		data.push(bin2hex_le(php, &(state as u64)));
	}

	fn unserialize(&mut self, data: ZArr) -> Option<()> {
		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if data.len() != 2 {
			return None;
		}

		let mut halves = [0; 2];
		for (i, half) in (0..).zip(&mut halves) {
			hex2bin_le(data.get_str(i)?, half)?;
		}
		self.state = php_random_uint128_t::from_u128(from_halves(halves));

		Some(())
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_pcgoneseq128xslrr64: php_random_algo = php_random_algo_serializable_for::<PcgOneseq128XslRr64>();

/* {{{ php_random_pcgoneseq128xslrr64_advance */
fn advance(state: &mut PcgOneseq128XslRr64, mut advance: u64) {
	let mut cur_mult = MULTIPLIER;
	let mut cur_plus = INCREMENT;
	let mut acc_mult: u128 = 1;
	let mut acc_plus: u128 = 0;

	while advance > 0 {
		if (advance & 1) != 0 {
			acc_mult = acc_mult.wrapping_mul(cur_mult);
			acc_plus = acc_plus.wrapping_mul(cur_mult).wrapping_add(cur_plus);
		}
		cur_plus = cur_mult.wrapping_add(1).wrapping_mul(cur_plus);
		cur_mult = cur_mult.wrapping_mul(cur_mult);
		advance /= 2;
	}

	state.state = php_random_uint128_t::from_u128(state.state.to_u128().wrapping_mul(acc_mult).wrapping_add(acc_plus));
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::__construct */
php_method! {
	fn zim_Random_Engine_PcgOneseq128XslRr64___construct(this: EngineThis<PcgOneseq128XslRr64>, php: Php, args: Args) -> () {
		let mut args = args.parse(0..=1)?;
		let seed: Option<StrOrLong> = args.optional(None)?;

		let seed = match seed {
			None => csprng::seed(php)?,
			/* char (byte: 8 bit) * 16 = 128 bits */
			Some(StrOrLong::Str(seed)) => seed_from_le_bytes(seed.as_bytes())
				.map(from_halves)
				.ok_or_else(|| argument_value_error(php, 1, c"must be a 16 byte (128 bit) string"))?,
			Some(StrOrLong::Long(seed)) => seed as u64 as u128,
		};

		seed128(this.state(), seed);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\PcgOneseq128XslRr64::jump() */
php_method! {
	fn zim_Random_Engine_PcgOneseq128XslRr64_jump(this: EngineThis<PcgOneseq128XslRr64>, php: Php, args: Args) -> () {
		let mut args = args.parse(1..=1)?;
		let advance: zend_long = args.required()?;

		if advance < 0 {
			return Err(argument_value_error(php, 1, c"must be greater than or equal to 0"));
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
