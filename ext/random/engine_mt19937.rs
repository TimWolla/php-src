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
use core::ffi::c_void;
use core::ptr::null_mut;
use zend::*;

const N: usize = 624; /* length of state vector */
const M: usize = 397; /* a period parameter */

/* Fails to compile if N does not match the length of the state vector in php_random.h. */
const _: fn(&php_random_status_state_mt19937) -> &[u32; N] = |s| &s.state;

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

fn mt19937_reload(state: &mut php_random_status_state_mt19937) {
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

assert_matches_header!(
	php_random_mt19937_seed32,
	php_random_mt19937_seed_default,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_mt19937_seed32(
	state: *mut php_random_status_state_mt19937,
	seed: u32,
) {
	let state = &mut *state;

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

unsafe extern "C" fn generate(state: *mut c_void) -> php_random_result {
	let s = &mut *state.cast::<php_random_status_state_mt19937>();

	if s.count >= N as u32 {
		mt19937_reload(s);
	}

	let mut s1 = s.state[s.count as usize];
	s.count += 1;
	s1 ^= s1 >> 11;
	s1 ^= (s1 << 7) & 0x9d2c5680;
	s1 ^= (s1 << 15) & 0xefc60000;

	php_random_result {
		size: size_of::<u32>(),
		result: (s1 ^ (s1 >> 18)) as u64,
	}
}

unsafe extern "C" fn range(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
	php_random_range(
		php_random_algo_with_state {
			algo: &raw const php_random_algo_mt19937,
			state,
		},
		min,
		max,
	)
}

unsafe extern "C" fn serialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_mt19937>();
	let mut t = zval_uninit();

	for i in 0..N {
		ZVAL_STR(&mut t, php_random_bin2hex_le((&raw const (*s).state[i]).cast(), size_of::<u32>()));
		zend_hash_next_index_insert(data, &mut t);
	}
	ZVAL_LONG(&mut t, (*s).count as zend_long);
	zend_hash_next_index_insert(data, &mut t);
	ZVAL_LONG(&mut t, (*s).mode as zend_long);
	zend_hash_next_index_insert(data, &mut t);

	true
}

unsafe extern "C" fn unserialize(state: *mut c_void, data: *mut HashTable) -> bool {
	let s = state.cast::<php_random_status_state_mt19937>();
	let mut t: *mut zval;

	/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
	if zend_hash_num_elements(data) != (N + 2) as u32 {
		return false;
	}

	for i in 0..N {
		t = zend_hash_index_find(data, i as zend_ulong);
		if t.is_null() || Z_TYPE_P(t) != IS_STRING || Z_STRLEN_P(t) != (2 * size_of::<u32>()) {
			return false;
		}
		if !php_random_hex2bin_le(Z_STR_P(t), (&raw mut (*s).state[i]).cast()) {
			return false;
		}
	}
	t = zend_hash_index_find(data, N as zend_ulong);
	if t.is_null() || Z_TYPE_P(t) != IS_LONG {
		return false;
	}
	(*s).count = Z_LVAL_P(t) as u32;
	if (*s).count > N as u32 {
		return false;
	}

	t = zend_hash_index_find(data, N as zend_ulong + 1);
	if t.is_null() || Z_TYPE_P(t) != IS_LONG {
		return false;
	}
	(*s).mode = Z_LVAL_P(t) as php_random_mt19937_mode;
	if (*s).mode != MT_RAND_MT19937 && (*s).mode != MT_RAND_PHP {
		return false;
	}

	true
}

#[unsafe(no_mangle)]
pub static php_random_algo_mt19937: php_random_algo = php_random_algo {
	state_size: size_of::<php_random_status_state_mt19937>(),
	generate: Some(generate),
	range: Some(range),
	serialize: Some(serialize),
	unserialize: Some(unserialize),
};

/* {{{ php_random_mt19937_seed_default */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_mt19937_seed_default(
	state: *mut php_random_status_state_mt19937,
) {
	let mut seed: u32 = 0;

	if php_random_bytes_silent((&raw mut seed).cast(), size_of_val(&seed)) == FAILURE {
		seed = php_random_generate_fallback_seed() as u32;
	}

	php_random_mt19937_seed32(state, seed);
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__construct() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Mt19937___construct(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;
	let state: *mut php_random_status_state_mt19937 = engine.state.cast();
	let mut seed: zend_long = 0;
	let mut mode = MT_RAND_MT19937 as zend_long;
	let mut seed_is_null = true;

	ZEND_PARSE_PARAMETERS!(execute_data, 0, 2, {
		Z_PARAM_OPTIONAL();
		Z_PARAM_LONG_OR_NULL(&mut seed, &mut seed_is_null);
		Z_PARAM_LONG(&mut mode);
	});

	const MODE_MT19937: zend_long = MT_RAND_MT19937 as zend_long;
	const MODE_PHP: zend_long = MT_RAND_PHP as zend_long;
	match mode {
		MODE_MT19937 => {
			(*state).mode = MT_RAND_MT19937;
		}
		MODE_PHP => {
			zend_error(E_DEPRECATED as i32, c"The MT_RAND_PHP variant of Mt19937 is deprecated".as_ptr());
			(*state).mode = MT_RAND_PHP;
		}
		_ => {
			zend_argument_value_error(2, c"must be either MT_RAND_MT19937 or MT_RAND_PHP".as_ptr());
			RETURN_THROWS!();
		}
	}

	if seed_is_null {
		/* MT19937 has a very large state, uses CSPRNG for seeding only */
		if php_random_bytes_throw((&raw mut seed).cast(), size_of_val(&seed)) == FAILURE {
			zend_throw_exception(random_ce_Random_RandomException, c"Failed to generate a random seed".as_ptr(), 0);
			RETURN_THROWS!();
		}
	}

	php_random_mt19937_seed32(state, seed as u32);
}
/* }}} */

/* {{{ Random\Engine\Mt19937::generate() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Mt19937_generate(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
) {
	let engine = (*Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data))).engine;

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	let generated = algo_generate(engine);
	if !EG!(exception).is_null() {
		RETURN_THROWS!();
	}

	let bytes = zend_string_alloc(generated.size, false);

	/* Endianness safe copy */
	for i in 0..generated.size {
		*ZSTR_VAL(bytes).add(i) = ((generated.result >> (i * 8)) & 0xff) as _;
	}
	*ZSTR_VAL(bytes).add(generated.size) = 0;

	RETURN_STR!(return_value, bytes);
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__serialize() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Mt19937___serialize(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
) {
	let engine = Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data));
	let mut t = zval_uninit();

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	array_init(return_value);

	/* members */
	ZVAL_EMPTY_ARRAY(&mut t);
	zend_hash_next_index_insert(Z_ARRVAL_P(return_value), &mut t);

	/* state */
	array_init(&mut t);
	zend_hash_next_index_insert(Z_ARRVAL_P(return_value), &mut t);
	if !((*(*engine).engine.algo).serialize.unwrap_unchecked())((*engine).engine.state, Z_ARRVAL_P(&t)) {
		zend_throw_exception(null_mut(), c"Engine serialize failed".as_ptr(), 0);
		RETURN_THROWS!();
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__unserialize() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Mt19937___unserialize(
	execute_data: *mut zend_execute_data,
	_return_value: *mut zval,
) {
	let engine = Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data));
	let mut d: *mut HashTable = null_mut();
	let mut t: *mut zval;

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_ARRAY_HT(&mut d);
	});

	/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
	if zend_hash_num_elements(d) != 2 {
		zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*engine).std.ce).name);
		RETURN_THROWS!();
	}

	/* members */
	t = zend_hash_index_find(d, 0);
	if t.is_null() || Z_TYPE_P(t) != IS_ARRAY {
		zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*engine).std.ce).name);
		RETURN_THROWS!();
	}
	object_properties_load(&raw mut (*engine).std, Z_ARRVAL_P(t));
	if !EG!(exception).is_null() {
		zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*engine).std.ce).name);
		RETURN_THROWS!();
	}

	/* state */
	t = zend_hash_index_find(d, 1);
	if t.is_null() || Z_TYPE_P(t) != IS_ARRAY {
		zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*engine).std.ce).name);
		RETURN_THROWS!();
	}
	if !((*(*engine).engine.algo).unserialize.unwrap_unchecked())((*engine).engine.state, Z_ARRVAL_P(t)) {
		zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*engine).std.ce).name);
		RETURN_THROWS!();
	}
}
/* }}} */

/* {{{ Random\Engine\Mt19937::__debugInfo() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Engine_Mt19937___debugInfo(
	execute_data: *mut zend_execute_data,
	return_value: *mut zval,
) {
	let engine = Z_RANDOM_ENGINE_P(ZEND_THIS(execute_data));
	let mut t = zval_uninit();

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	ZVAL_ARR(return_value, zend_array_dup(zend_std_get_properties_ex(&raw mut (*engine).std)));

	if let Some(serialize) = (*(*engine).engine.algo).serialize {
		array_init(&mut t);
		zend_hash_str_add(Z_ARRVAL_P(return_value), c"__states".as_ptr(), c"__states".count_bytes(), &mut t);
		if !serialize((*engine).engine.state, Z_ARRVAL_P(&t)) {
			zend_throw_exception(null_mut(), c"Engine serialize failed".as_ptr(), 0);
			RETURN_THROWS!();
		}
	}
}
/* }}} */
