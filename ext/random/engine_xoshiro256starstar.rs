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
use zend::php_random_status_state_xoshiro256starstar as Xoshiro256StarStar;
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
fn generate_state(s: &mut Xoshiro256StarStar) -> u64 {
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

fn jump(state: &mut Xoshiro256StarStar, jmp: &[u64; 4]) {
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

const JUMP: [u64; 4] = [0x180ec6d33cfd0aba, 0xd5a61266f0c9392c, 0xa9582618e03fc9aa, 0x39abdc4529b1661c];
const JUMP_LONG: [u64; 4] = [0x76e15d3efefdcbbf, 0xc5004e441c522fb3, 0x77710069854ee241, 0x39109bb02acbe635];

pub fn seed256(state: &mut Xoshiro256StarStar, s: [u64; 4]) {
	state.state = s;
}

fn seed64(state: &mut Xoshiro256StarStar, mut seed: u64) {
	let mut s: [u64; 4] = [0; 4];

	s[0] = splitmix64(&mut seed);
	s[1] = splitmix64(&mut seed);
	s[2] = splitmix64(&mut seed);
	s[3] = splitmix64(&mut seed);

	seed256(state, s);
}

/* SAFETY: The state is an array of integers and ALGO is defined for it below. */
unsafe impl Algo for Xoshiro256StarStar {
	const ALGO: &'static php_random_algo = &php_random_algo_xoshiro256starstar;

	#[inline(always)]
	fn generate(&mut self) -> php_random_result {
		php_random_result {
			size: size_of::<u64>(),
			result: generate_state(self),
		}
	}
}

impl SerializableAlgo for Xoshiro256StarStar {
	fn serialize(&self, data: &mut ZArrMut) -> bool {
		for i in 0..4 {
			data.push(bin2hex_le(&self.state[i]));
		}

		true
	}

	fn unserialize(&mut self, data: ZArr) -> bool {
		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if data.len() != 4 {
			return false;
		}

		for i in 0..4 {
			let Some(t) = data.get_str(i as zend_ulong) else {
				return false;
			};
			if !hex2bin_le(t, &mut self.state[i]) {
				return false;
			}
		}

		self.state != [0; 4]
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_xoshiro256starstar: php_random_algo = php_random_algo_serializable_for::<Xoshiro256StarStar>();

/* {{{ Random\Engine\Xoshiro256StarStar::jump() */
PHP_METHOD! {
	fn zim_Random_Engine_Xoshiro256StarStar_jump(this: EngineThis<Xoshiro256StarStar>, args: Args) -> () {
		args.none()?;

		jump(this.state(), &JUMP);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::jumpLong() */
PHP_METHOD! {
	fn zim_Random_Engine_Xoshiro256StarStar_jumpLong(this: EngineThis<Xoshiro256StarStar>, args: Args) -> () {
		args.none()?;

		jump(this.state(), &JUMP_LONG);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Xoshiro256StarStar::__construct */
PHP_METHOD! {
	fn zim_Random_Engine_Xoshiro256StarStar___construct(this: EngineThis<Xoshiro256StarStar>, args: Args) -> () {
		let mut seed = None;

		PARSE_ARGS!(args, 0, 1, {
			Z_PARAM_OPTIONAL();
			Z_PARAM_STR_OR_LONG_OR_NULL(&mut seed);
		})?;

		let state = this.state();

		match seed {
			None => {
				let mut t: [u64; 4];

				loop {
					t = php_random_value_throw()
						.map_err(|_| throw_exception(RandomException(), c"Failed to generate a random seed", 0))?;
					if t != [0; 4] {
						break;
					}
				}

				seed256(state, t);
			}
			Some(StrOrLong::Str(str_seed)) => {
				/* char (byte: 8 bit) * 32 = 256 bits */
				let Ok(bytes) = <&[u8; 32]>::try_from(str_seed.as_bytes()) else {
					return Err(argument_value_error(1, c"must be a 32 byte (256 bit) string"));
				};

				let mut t: [u64; 4] = [0; 4];

				/* Endianness safe copy */
				for i in 0..4 {
					for j in 0..8 {
						t[i] += (bytes[(i * 8) + j] as u64) << (j * 8);
					}
				}

				if t == [0; 4] {
					return Err(argument_value_error(1, c"must not consist entirely of NUL bytes"));
				}

				seed256(state, t);
			}
			Some(StrOrLong::Long(int_seed)) => seed64(state, int_seed as u64),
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
