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

use crate::bindings::*;
use crate::csprng;
use crate::php_random::*;
use crate::bindings::php_random_status_state_xoshiro256starstar as Xoshiro256StarStar;
use zend::*;
fn splitmix64(seed: &mut u64) -> u64 {
	*seed = seed.wrapping_add(0x9e3779b97f4a7c15);

	let mut r = *seed;
	r = (r ^ (r >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
	r = (r ^ (r >> 27)).wrapping_mul(0x94d049bb133111eb);
	r ^ (r >> 31)
}

pub fn generate_state(s: &mut Xoshiro256StarStar) -> u64 {
	let r = s.state[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
	let t = s.state[1] << 17;

	s.state[2] ^= s.state[0];
	s.state[3] ^= s.state[1];
	s.state[1] ^= s.state[2];
	s.state[0] ^= s.state[3];

	s.state[2] ^= t;

	s.state[3] = s.state[3].rotate_left(45);

	r
}

fn jump(state: &mut Xoshiro256StarStar, jmp: &[u64; 4]) {
	let mut new_state = [0; 4];

	for word in jmp {
		for bit in 0..u64::BITS {
			if (word & 1 << bit) != 0 {
				for (new, old) in new_state.iter_mut().zip(state.state) {
					*new ^= old;
				}
			}

			generate_state(state);
		}
	}

	state.state = new_state;
}

const JUMP: [u64; 4] = [0x180ec6d33cfd0aba, 0xd5a61266f0c9392c, 0xa9582618e03fc9aa, 0x39abdc4529b1661c];
const JUMP_LONG: [u64; 4] = [0x76e15d3efefdcbbf, 0xc5004e441c522fb3, 0x77710069854ee241, 0x39109bb02acbe635];

pub fn seed256(state: &mut Xoshiro256StarStar, s: [u64; 4]) {
	state.state = s;
}

fn seed64(state: &mut Xoshiro256StarStar, mut seed: u64) {
	seed256(state, core::array::from_fn(|_| splitmix64(&mut seed)));
}

/* SAFETY: The state is an array of integers and ALGO is defined for it below. */
unsafe impl Algo for Xoshiro256StarStar {
	const ALGO: &'static php_random_algo = &php_random_algo_xoshiro256starstar;
	fn generate(&mut self, _php: Php) -> php_random_result {
		php_random_result {
			size: size_of::<u64>(),
			result: generate_state(self),
		}
	}
}

impl SerializableAlgo for Xoshiro256StarStar {
	fn serialize(&self, php: Php, data: &mut ZArrMut) {
		for word in &self.state {
			data.push(bin2hex_le(php, word));
		}
	}

	fn unserialize(&mut self, data: ZArr) -> Option<()> {
		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if data.len() as usize != self.state.len() {
			return None;
		}

		for (i, word) in (0..).zip(&mut self.state) {
			hex2bin_le(data.get_str(i)?, word)?;
		}

		/* An all-zero state is invalid. */
		(self.state != [0; 4]).then_some(())
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_xoshiro256starstar: php_random_algo = php_random_algo_serializable_for::<Xoshiro256StarStar>();

/* {{{ Random\Engine\Xoshiro256StarStar::jump() */
php_method! {
	fn zim_Random_Engine_Xoshiro256StarStar_jump(this: EngineThis<Xoshiro256StarStar>, args: Args) -> () {
		args.none()?;

		jump(this.state(), &JUMP);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::jumpLong() */
php_method! {
	fn zim_Random_Engine_Xoshiro256StarStar_jumpLong(this: EngineThis<Xoshiro256StarStar>, args: Args) -> () {
		args.none()?;

		jump(this.state(), &JUMP_LONG);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::__construct */
php_method! {
	fn zim_Random_Engine_Xoshiro256StarStar___construct(this: EngineThis<Xoshiro256StarStar>, php: Php, args: Args) -> () {
		let mut args = args.parse(0..=1)?;
		let seed: Option<StrOrLong> = args.optional(None)?;

		let state = this.state();

		match seed {
			None => loop {
				let seed = csprng::seed(php)?;
				if seed != [0; 4] {
					seed256(state, seed);
					break;
				}
			},
			Some(StrOrLong::Str(seed)) => {
				/* char (byte: 8 bit) * 32 = 256 bits */
				let Some(seed) = seed_from_le_bytes(seed.as_bytes()) else {
					return Err(argument_value_error(php, 1, c"must be a 32 byte (256 bit) string"));
				};

				if seed == [0; 4] {
					return Err(argument_value_error(php, 1, c"must not consist entirely of NUL bytes"));
				}

				seed256(state, seed);
			}
			Some(StrOrLong::Long(seed)) => seed64(state, seed as u64),
		}

		Ok(())
	}
}
/* }}} */

/* The C API */

assert_matches_header!(
	php_random_xoshiro256starstar_seed256,
	php_random_xoshiro256starstar_seed64,
	php_random_xoshiro256starstar_jump,
	php_random_xoshiro256starstar_jump_long,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_seed256(
	state: *mut Xoshiro256StarStar,
	s0: u64,
	s1: u64,
	s2: u64,
	s3: u64,
) {
	seed256(unsafe { &mut *state }, [s0, s1, s2, s3]);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_seed64(state: *mut Xoshiro256StarStar, seed: u64) {
	seed64(unsafe { &mut *state }, seed);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_jump(state: *mut Xoshiro256StarStar) {
	jump(unsafe { &mut *state }, &JUMP);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_xoshiro256starstar_jump_long(state: *mut Xoshiro256StarStar) {
	jump(unsafe { &mut *state }, &JUMP_LONG);
}
