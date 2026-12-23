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
   | Authors: Rasmus Lerdorf <rasmus@php.net>                             |
   |          Zeev Suraski <zeev@php.net>                                 |
   |          Pedro Melo <melo@ip.pt>                                     |
   |          Sterling Hughes <sterling@php.net>                          |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   |                                                                      |
   | Based on code from: Richard J. Wagner <rjwagner@writeme.com>         |
   |                     Makoto Matsumoto <matumoto@math.keio.ac.jp>      |
   |                     Takuji Nishimura                                 |
   |                     Shawn Cokus <Cokus@math.washington.edu>          |
   +----------------------------------------------------------------------+
*/

/*
	The following mt19937 algorithms are based on a C++ class MTRand by
	Richard J. Wagner. For more information see the web page at
	http://www.math.sci.hiroshima-u.ac.jp/~m-mat/MT/VERSIONS/C-LANG/MersenneTwister.h

	Mersenne Twister random number generator -- a C++ class MTRand
	Based on code by Makoto Matsumoto, Takuji Nishimura, and Shawn Cokus
	Richard J. Wagner  v1.0  15 May 2003  rjwagner@writeme.com

	The Mersenne Twister is an algorithm for generating random numbers.  It
	was designed with consideration of the flaws in various other generators.
	The period, 2^19937-1, and the order of equidistribution, 623 dimensions,
	are far greater.  The generator is also fast; it avoids multiplication and
	division, and it benefits from caches and pipelines.  For more information
	see the inventors' web page at http://www.math.sci.hiroshima-u.ac.jp/~m-mat/MT/emt.html

	Reference
	M. Matsumoto and T. Nishimura, "Mersenne Twister: A 623-Dimensionally
	Equidistributed Uniform Pseudo-Random Number Generator", ACM Transactions on
	Modeling and Computer Simulation, Vol. 8, No. 1, January 1998, pp 3-30.

	Copyright (C) 1997 - 2002, Makoto Matsumoto and Takuji Nishimura,
	Copyright (C) 2000 - 2003, Richard J. Wagner
	All rights reserved.

	Redistribution and use in source and binary forms, with or without
	modification, are permitted provided that the following conditions
	are met:

	1. Redistributions of source code must retain the above copyright
	   notice, this list of conditions and the following disclaimer.

	2. Redistributions in binary form must reproduce the above copyright
	   notice, this list of conditions and the following disclaimer in the
	   documentation and/or other materials provided with the distribution.

	3. The names of its contributors may not be used to endorse or promote
	   products derived from this software without specific prior written
	   permission.

	THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
	"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
	LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
	A PARTICULAR PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT OWNER OR
	CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
	EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
	PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
	PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
	LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
	NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
	SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
*/

use crate::php_random::*;
use crate::php_random_csprng::*;
use crate::random::generate_fallback_seed;
use zend::php_random_status_state_mt19937 as Mt19937;
use zend::*;

const N: usize = 624; /* length of state vector */
const M: usize = 397; /* a period parameter */

/* Fails to compile if N does not match the length of the state vector in php_random.h. */
const _: fn(&Mt19937) -> &[u32; N] = |s| &s.state;

/// mask all but highest   bit of u
#[inline(always)]
const fn hiBit(u: u32) -> u32 {
	u & 0x80000000
}
/// mask all but lowest    bit of u
#[inline(always)]
const fn loBit(u: u32) -> u32 {
	u & 0x00000001
}
/// mask     the highest   bit of u
#[inline(always)]
const fn loBits(u: u32) -> u32 {
	u & 0x7FFFFFFF
}
/// move hi bit of u to hi bit of v
#[inline(always)]
const fn mixBits(u: u32, v: u32) -> u32 {
	hiBit(u) | loBits(v)
}

#[inline(always)]
const fn twist(m: u32, u: u32, v: u32) -> u32 {
	m ^ (mixBits(u, v) >> 1) ^ (loBit(v).wrapping_neg() & 0x9908b0df)
}
#[inline(always)]
const fn twist_php(m: u32, u: u32, v: u32) -> u32 {
	m ^ (mixBits(u, v) >> 1) ^ (loBit(u).wrapping_neg() & 0x9908b0df)
}

fn mt19937_reload(state: &mut Mt19937) {
	let p = &mut state.state;

	if state.mode == MT_RAND_MT19937 {
		for i in 0..N - M {
			p[i] = twist(p[i + M], p[i], p[i + 1]);
		}
		for i in N - M..N - 1 {
			p[i] = twist(p[i + M - N], p[i], p[i + 1]);
		}
		p[N - 1] = twist(p[M - 1], p[N - 1], p[0]);
	} else {
		for i in 0..N - M {
			p[i] = twist_php(p[i + M], p[i], p[i + 1]);
		}
		for i in N - M..N - 1 {
			p[i] = twist_php(p[i + M - N], p[i], p[i + 1]);
		}
		p[N - 1] = twist_php(p[M - 1], p[N - 1], p[0]);
	}

	state.count = 0;
}

pub fn seed32(state: &mut Mt19937, seed: u32) {
	/* Initialize generator state with seed
	   See Knuth TAOCP Vol 2, 3rd Ed, p.106 for multiplier.
	   In previous versions, most significant bits (MSBs) of the seed affect
	   only MSBs of the state array.  Modified 9 Jan 2002 by Makoto Matsumoto. */
	state.state[0] = seed;
	for i in 1..N {
		let prev_state = state.state[i - 1];
		state.state[i] = 1812433253u32
			.wrapping_mul(prev_state ^ (prev_state >> 30))
			.wrapping_add(i as u32);
	}
	state.count = N as u32;

	mt19937_reload(state);
}

/* SAFETY: The state consists of integers and ALGO is defined for it below. */
unsafe impl Algo for Mt19937 {
	const ALGO: &'static php_random_algo = &php_random_algo_mt19937;

	#[inline(always)]
	fn generate(&mut self) -> php_random_result {
		if self.count >= N as u32 {
			mt19937_reload(self);
		}

		let mut s1 = self.state[self.count as usize];
		self.count += 1;
		s1 ^= s1 >> 11;
		s1 ^= (s1 << 7) & 0x9d2c5680;
		s1 ^= (s1 << 15) & 0xefc60000;

		php_random_result {
			size: size_of::<u32>(),
			result: (s1 ^ (s1 >> 18)) as u64,
		}
	}
}

impl SerializableAlgo for Mt19937 {
	fn serialize(&self, data: &mut ZArrMut) -> bool {
		for i in 0..N {
			data.push(bin2hex_le(&self.state[i]));
		}
		data.push(self.count as zend_long);
		data.push(self.mode as zend_long);

		true
	}

	fn unserialize(&mut self, data: ZArr) -> bool {
		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if data.len() != (N + 2) as u32 {
			return false;
		}

		for i in 0..N {
			let Some(t) = data.get_str(i as zend_ulong) else {
				return false;
			};
			if !hex2bin_le(t, &mut self.state[i]) {
				return false;
			}
		}
		let Some(t) = data.get_long(N as zend_ulong) else {
			return false;
		};
		self.count = t as u32;
		if self.count > N as u32 {
			return false;
		}

		let Some(t) = data.get_long(N as zend_ulong + 1) else {
			return false;
		};
		self.mode = t as php_random_mt19937_mode;
		if self.mode != MT_RAND_MT19937 && self.mode != MT_RAND_PHP {
			return false;
		}

		true
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_mt19937: php_random_algo = php_random_algo_serializable_for::<Mt19937>();

/* {{{ php_random_mt19937_seed_default */
pub fn seed_default(state: &mut Mt19937) {
	let seed: u32 = php_random_value_silent().unwrap_or_else(|_| generate_fallback_seed() as u32);

	seed32(state, seed);
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__construct() */
PHP_METHOD! {
	fn zim_Random_Engine_Mt19937___construct(this: EngineThis<Mt19937>, args: Args) -> () {
		let mut seed: Option<zend_long> = None;
		let mut mode = MT_RAND_MT19937 as zend_long;

		PARSE_ARGS!(args, 0, 2, {
			Z_PARAM_OPTIONAL();
			Z_PARAM_LONG_OR_NULL(&mut seed);
			Z_PARAM_LONG(&mut mode);
		})?;

		const MODE_MT19937: zend_long = MT_RAND_MT19937 as zend_long;
		const MODE_PHP: zend_long = MT_RAND_PHP as zend_long;
		let mode = match mode {
			MODE_MT19937 => MT_RAND_MT19937,
			MODE_PHP => {
				/* Might run userland code, thus needs to happen before obtaining the state. */
				deprecated(c"The MT_RAND_PHP variant of Mt19937 is deprecated");
				MT_RAND_PHP
			}
			_ => return Err(argument_value_error(2, c"must be either MT_RAND_MT19937 or MT_RAND_PHP")),
		};

		let state = this.state();
		state.mode = mode;

		let seed = match seed {
			Some(seed) => seed,
			/* MT19937 has a very large state, uses CSPRNG for seeding only */
			None => php_random_value_throw()
				.map_err(|_| throw_exception(RandomException(), c"Failed to generate a random seed", 0))?,
		};

		seed32(state, seed as u32);

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::generate() */
PHP_METHOD! {
	fn zim_Random_Engine_Mt19937_generate(this: AnyEngineThis, args: Args) -> ZString {
		args.none()?;

		let generated = this.engine().generate()?;

		let mut bytes = ZStringBuilder::new(generated.size);

		/* Endianness safe copy */
		for i in 0..generated.size {
			bytes.push([((generated.result >> (i * 8)) & 0xff) as u8]);
		}

		Ok(bytes.finish())
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__serialize() */
PHP_METHOD! {
	fn zim_Random_Engine_Mt19937___serialize(this: AnyEngineThis, args: Args) -> ZArray {
		args.none()?;

		let mut retval = ZArray::new();

		/* members */
		retval.as_mut().push(ZVal::empty_array());

		/* state */
		let mut t = ZArray::new();
		if this.engine().serialize(&mut t) != Some(true) {
			return Err(throw_exception(ClassEntry::Exception(), c"Engine serialize failed", 0));
		}
		retval.as_mut().push(t);

		Ok(retval)
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__unserialize() */
PHP_METHOD! {
	fn zim_Random_Engine_Mt19937___unserialize(this: AnyEngineThis, args: Args) -> () {
		let mut d = ZArr::default();

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_ARRAY(&mut d);
		})?;

		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if d.len() != 2 {
			return Err(this.throw_invalid_serialization_data());
		}

		/* members */
		let Some(t) = d.get_array(0) else {
			return Err(this.throw_invalid_serialization_data());
		};
		if this.std().load_properties(t).is_err() {
			return Err(this.throw_invalid_serialization_data());
		}

		/* state */
		let Some(t) = d.get_array(1) else {
			return Err(this.throw_invalid_serialization_data());
		};
		if !this.engine().unserialize(t) {
			return Err(this.throw_invalid_serialization_data());
		}

		Ok(())
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__debugInfo() */
PHP_METHOD! {
	fn zim_Random_Engine_Mt19937___debugInfo(this: AnyEngineThis, args: Args) -> ZArray {
		args.none()?;

		let mut retval = this.std().dup_properties();

		let mut t = ZArray::new();
		if let Some(success) = this.engine().serialize(&mut t) {
			if !success {
				return Err(throw_exception(ClassEntry::Exception(), c"Engine serialize failed", 0));
			}
			retval.as_mut().add(c"__states", t);
		}

		Ok(retval)
	}
}
/* }}} */

/* The C API */

assert_matches_header!(
	php_random_mt19937_seed32,
	php_random_mt19937_seed_default,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_mt19937_seed32(state: *mut Mt19937, seed: u32) {
	seed32(unsafe { &mut *state }, seed);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_mt19937_seed_default(state: *mut Mt19937) {
	seed_default(unsafe { &mut *state });
}
