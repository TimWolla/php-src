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
   | Authors: Sammy Kaye Powers <me@sammyk.me>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   |          Tim Düsterhus <timwolla@php.net>                            |
   +----------------------------------------------------------------------+
*/

use crate::php_random::*;
use crate::php_random_csprng::*;
use core::ffi::{c_char, c_int, c_uchar, c_void};
use core::mem::{MaybeUninit, offset_of, zeroed};
use core::ptr::null_mut;
use zend::*;

/* PHPAPI ZEND_DECLARE_MODULE_GLOBALS(random) */
#[cfg(not(zts))]
#[unsafe(no_mangle)]
pub static mut random_globals: zend_random_globals = unsafe { zeroed() };
#[cfg(zts)]
#[unsafe(no_mangle)]
pub static mut random_globals_id: ts_rsrc_id = 0;

#[unsafe(no_mangle)]
pub static mut random_ce_Random_Engine: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_CryptoSafeEngine: *mut zend_class_entry = null_mut();

#[unsafe(no_mangle)]
pub static mut random_ce_Random_Engine_Mt19937: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_Engine_PcgOneseq128XslRr64: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_Engine_Xoshiro256StarStar: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_Engine_Secure: *mut zend_class_entry = null_mut();

#[unsafe(no_mangle)]
pub static mut random_ce_Random_Randomizer: *mut zend_class_entry = null_mut();

#[unsafe(no_mangle)]
pub static mut random_ce_Random_IntervalBoundary: *mut zend_class_entry = null_mut();

#[unsafe(no_mangle)]
pub static mut random_ce_Random_RandomError: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_BrokenRandomEngineError: *mut zend_class_entry = null_mut();
#[unsafe(no_mangle)]
pub static mut random_ce_Random_RandomException: *mut zend_class_entry = null_mut();

static mut random_engine_mt19937_object_handlers: zend_object_handlers = unsafe { zeroed() };
static mut random_engine_pcgoneseq128xslrr64_object_handlers: zend_object_handlers = unsafe { zeroed() };
static mut random_engine_xoshiro256starstar_object_handlers: zend_object_handlers = unsafe { zeroed() };
static mut random_engine_secure_object_handlers: zend_object_handlers = unsafe { zeroed() };
static mut random_randomizer_object_handlers: zend_object_handlers = unsafe { zeroed() };

assert_matches_header!(
	php_random_range32,
	php_random_range64,
	php_random_range,
	php_random_status_alloc,
	php_random_status_copy,
	php_random_status_free,
	php_random_engine_common_init,
	php_random_engine_common_free_object,
	php_random_engine_common_clone_object,
	php_random_default_algo,
	php_random_default_status,
	php_random_bin2hex_le,
	php_random_hex2bin_le,
	php_combined_lcg,
	php_mt_srand,
	php_mt_rand,
	php_mt_rand_range,
	php_mt_rand_common,
	php_random_generate_fallback_seed_ex,
	php_random_generate_fallback_seed,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_range32(engine: php_random_algo_with_state, mut umax: u32) -> u32 {
	let mut result: u32;
	let mut total_size: usize;

	result = 0;
	total_size = 0;
	loop {
		let r = algo_generate(engine);
		result |= (r.result as u32) << (total_size * 8);
		total_size += r.size;
		if !EG!(exception).is_null() {
			return 0;
		}
		if total_size >= size_of::<u32>() {
			break;
		}
	}

	/* Special case where no modulus is required */
	if umax == u32::MAX {
		return result;
	}

	/* Increment the max so range is inclusive of max */
	umax += 1;

	/* Powers of two are not biased */
	if (umax & (umax - 1)) == 0 {
		return result & (umax - 1);
	}

	/* Ceiling under which UINT32_MAX % max == 0 */
	let limit = u32::MAX - (u32::MAX % umax) - 1;

	/* Discard numbers over the limit to avoid modulo bias */
	let mut count: u32 = 0;
	while result > limit {
		/* If the requirements cannot be met in a cycles, return fail */
		count += 1;
		if count > PHP_RANDOM_RANGE_ATTEMPTS {
			zend_throw_error(random_ce_Random_BrokenRandomEngineError, c"Failed to generate an acceptable random number in %d attempts".as_ptr(), PHP_RANDOM_RANGE_ATTEMPTS);
			return 0;
		}

		result = 0;
		total_size = 0;
		loop {
			let r = algo_generate(engine);
			result |= (r.result as u32) << (total_size * 8);
			total_size += r.size;
			if !EG!(exception).is_null() {
				return 0;
			}
			if total_size >= size_of::<u32>() {
				break;
			}
		}
	}

	result % umax
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_range64(engine: php_random_algo_with_state, mut umax: u64) -> u64 {
	let mut result: u64;
	let mut total_size: usize;

	result = 0;
	total_size = 0;
	loop {
		let r = algo_generate(engine);
		result |= r.result << (total_size * 8);
		total_size += r.size;
		if !EG!(exception).is_null() {
			return 0;
		}
		if total_size >= size_of::<u64>() {
			break;
		}
	}

	/* Special case where no modulus is required */
	if umax == u64::MAX {
		return result;
	}

	/* Increment the max so range is inclusive of max */
	umax += 1;

	/* Powers of two are not biased */
	if (umax & (umax - 1)) == 0 {
		return result & (umax - 1);
	}

	/* Ceiling under which UINT64_MAX % max == 0 */
	let limit = u64::MAX - (u64::MAX % umax) - 1;

	/* Discard numbers over the limit to avoid modulo bias */
	let mut count: u32 = 0;
	while result > limit {
		/* If the requirements cannot be met in a cycles, return fail */
		count += 1;
		if count > PHP_RANDOM_RANGE_ATTEMPTS {
			zend_throw_error(random_ce_Random_BrokenRandomEngineError, c"Failed to generate an acceptable random number in %d attempts".as_ptr(), PHP_RANDOM_RANGE_ATTEMPTS);
			return 0;
		}

		result = 0;
		total_size = 0;
		loop {
			let r = algo_generate(engine);
			result |= r.result << (total_size * 8);
			total_size += r.size;
			if !EG!(exception).is_null() {
				return 0;
			}
			if total_size >= size_of::<u64>() {
				break;
			}
		}
	}

	result % umax
}

unsafe extern "C" fn php_random_engine_mt19937_new(ce: *mut zend_class_entry) -> *mut zend_object {
	&raw mut (*php_random_engine_common_init(ce, &raw const php_random_algo_mt19937)).std
}

unsafe extern "C" fn php_random_engine_pcgoneseq128xslrr64_new(ce: *mut zend_class_entry) -> *mut zend_object {
	&raw mut (*php_random_engine_common_init(ce, &raw const php_random_algo_pcgoneseq128xslrr64)).std
}

unsafe extern "C" fn php_random_engine_xoshiro256starstar_new(ce: *mut zend_class_entry) -> *mut zend_object {
	&raw mut (*php_random_engine_common_init(ce, &raw const php_random_algo_xoshiro256starstar)).std
}

unsafe extern "C" fn php_random_engine_secure_new(ce: *mut zend_class_entry) -> *mut zend_object {
	&raw mut (*php_random_engine_common_init(ce, &raw const php_random_algo_secure)).std
}

unsafe extern "C" fn php_random_randomizer_new(ce: *mut zend_class_entry) -> *mut zend_object {
	let randomizer: *mut php_random_randomizer = zend_object_alloc(size_of::<php_random_randomizer>(), ce).cast();

	zend_object_std_init(&raw mut (*randomizer).std, ce);
	object_properties_init(&raw mut (*randomizer).std, ce);

	&raw mut (*randomizer).std
}

unsafe extern "C" fn randomizer_free_obj(object: *mut zend_object) {
	let randomizer = php_random_randomizer_from_obj(object);

	if (*randomizer).is_userland_algo {
		php_random_status_free((*randomizer).engine.state, false);
	}

	zend_object_std_dtor(&raw mut (*randomizer).std);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_alloc(algo: *const php_random_algo, persistent: bool) -> *mut c_void {
	if (*algo).state_size > 0 { pecalloc!(1, (*algo).state_size, persistent) } else { null_mut() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_copy(
	algo: *const php_random_algo,
	old_status: *mut c_void,
	new_status: *mut c_void,
) -> *mut c_void {
	core::ptr::copy_nonoverlapping(old_status.cast::<u8>(), new_status.cast(), (*algo).state_size);
	new_status
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_free(status: *mut c_void, persistent: bool) {
	pefree!(status, persistent);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_init(
	ce: *mut zend_class_entry,
	algo: *const php_random_algo,
) -> *mut php_random_engine {
	let engine: *mut php_random_engine = zend_object_alloc(size_of::<php_random_engine>(), ce).cast();

	zend_object_std_init(&raw mut (*engine).std, ce);
	object_properties_init(&raw mut (*engine).std, ce);

	(*engine).engine = php_random_algo_with_state {
		algo,
		state: php_random_status_alloc(algo, false),
	};

	engine
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_free_object(object: *mut zend_object) {
	let engine = php_random_engine_from_obj(object);

	php_random_status_free((*engine).engine.state, false);
	zend_object_std_dtor(object);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_clone_object(object: *mut zend_object) -> *mut zend_object {
	let old_engine = php_random_engine_from_obj(object);
	let ce = (*old_engine).std.ce;
	let new_engine = php_random_engine_from_obj(((*ce).__bindgen_anon_2.create_object.unwrap_unchecked())(ce));

	(*new_engine).engine.algo = (*old_engine).engine.algo;
	if !(*old_engine).engine.state.is_null() {
		(*new_engine).engine.state = php_random_status_copy((*old_engine).engine.algo, (*old_engine).engine.state, (*new_engine).engine.state);
	}

	zend_objects_clone_members(&raw mut (*new_engine).std, &raw mut (*old_engine).std);

	&raw mut (*new_engine).std
}

/* {{{ php_random_range */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_range(engine: php_random_algo_with_state, min: zend_long, max: zend_long) -> zend_long {
	let umax = (max as zend_ulong).wrapping_sub(min as zend_ulong);

	if umax as u64 > u32::MAX as u64 {
		return php_random_range64(engine, umax as u64).wrapping_add(min as u64) as zend_long;
	}

	(php_random_range32(engine, umax as u32) as zend_long).wrapping_add(min)
}
/* }}} */

/* {{{ php_random_default_algo */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_default_algo() -> *const php_random_algo {
	&raw const php_random_algo_mt19937
}
/* }}} */

/* {{{ php_random_default_status */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_default_status() -> *mut c_void {
	let state = &raw mut RANDOM_G!(mt19937);

	if !RANDOM_G!(mt19937_seeded) {
		(*state).mode = MT_RAND_MT19937;
		php_random_mt19937_seed_default(state);
		RANDOM_G!(mt19937_seeded) = true;
	}

	state.cast()
}
/* }}} */

/* this is read-only, so it's ok */
static hexconvtab: [u8; 16] = *b"0123456789abcdef";

/* {{{ php_random_bin2hex_le */
/* stolen from standard/string.c */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bin2hex_le(ptr: *const c_void, len: usize) -> *mut zend_string {
	let ptr = ptr.cast::<c_uchar>();
	let str = zend_string_safe_alloc(len, 2 * size_of::<c_char>());
	let mut i = 0;

	for h in 0..len {
		/* force little endian */
		let j = if cfg!(target_endian = "big") { len - 1 - h } else { h };

		*ZSTR_VAL(str).add(i) = hexconvtab[(*ptr.add(j) >> 4) as usize] as c_char;
		i += 1;
		*ZSTR_VAL(str).add(i) = hexconvtab[(*ptr.add(j) & 15) as usize] as c_char;
		i += 1;
	}
	*ZSTR_VAL(str).add(i) = 0;

	str
}
/* }}} */

/* {{{ php_random_hex2bin_le */
/* stolen from standard/string.c */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_hex2bin_le(hexstr: *mut zend_string, dest: *mut c_void) -> bool {
	/// Returns the value of a single hexadecimal digit without branching on the type of digit.
	#[inline(always)]
	const fn nibble(c: c_uchar) -> Option<c_uchar> {
		let l = c & !0x20;
		let is_letter = (((l as i32 - b'A' as i32) ^ (l as i32 - b'F' as i32 - 1)) as u32 >> (u32::BITS - 1)) as i32;

		/* basically (c >= '0' && c <= '9') || (l >= 'A' && l <= 'F') */
		if ((((c ^ b'0') as i32 - 10) >> (u32::BITS - 1)) | is_letter) != 0 {
			Some((l as i32 - 0x10 - 0x27 * is_letter) as c_uchar)
		} else {
			None
		}
	}

	let len = ZSTR_LEN(hexstr) >> 1;
	let str = ZSTR_VAL(hexstr).cast::<c_uchar>();
	let ptr = dest.cast::<c_uchar>();
	let mut i = 0;

	for h in 0..len {
		/* force little endian */
		let j = if cfg!(target_endian = "big") { len - 1 - h } else { h };

		let Some(hi) = nibble(*str.add(i)) else {
			return false;
		};
		i += 1;
		let Some(lo) = nibble(*str.add(i)) else {
			return false;
		};
		i += 1;
		*ptr.add(j) = (hi << 4) | lo;
	}

	true
}
/* }}} */

/* {{{ php_combined_lcg */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_combined_lcg() -> f64 {
	let state = &raw mut RANDOM_G!(combined_lcg);

	if !RANDOM_G!(combined_lcg_seeded) {
		let mut seed: u64 = 0;

		if php_random_bytes_silent((&raw mut seed).cast(), size_of_val(&seed)) == FAILURE {
			seed = php_random_generate_fallback_seed();
		}

		(*state)[0] = (seed & 0xffffffff) as i32;
		(*state)[1] = (seed >> 32) as i32;
		RANDOM_G!(combined_lcg_seeded) = true;
	}

	/*
	 * combinedLCG() returns a pseudo random number in the range of (0, 1).
	 * The function combines two CGs with periods of
	 * 2^31 - 85 - 1 and 2^31 - 249 - 1. The period of this function
	 * is equal to the product of the two underlying periods, divided
	 * by factors shared by the underlying periods, i.e. 2.3 * 10^18.
	 *
	 * see: https://library.sciencemadness.org/lanl1_a/lib-www/numerica/f7-1.pdf
	 */
	const fn PHP_COMBINED_LCG_MODMULT(a: i32, b: i32, c: i32, m: i32, mut s: i32) -> i32 {
		let q = s / a;
		s = b * (s - a * q) - c * q;
		if s < 0 {
			s += m;
		}
		s
	}

	/* state[0] = (state[0] * 40014) % 2147483563; */
	(*state)[0] = PHP_COMBINED_LCG_MODMULT(53668, 40014, 12211, 2147483563, (*state)[0]);
	/* state[1] = (state[1] * 40692) % 2147483399; */
	(*state)[1] = PHP_COMBINED_LCG_MODMULT(52774, 40692, 3791, 2147483399, (*state)[1]);

	let mut z = (*state)[0] - (*state)[1];
	if z < 1 {
		z += 2147483562;
	}

	z as u64 as f64 * 4.656613e-10
}
/* }}} */

/* {{{ php_mt_srand */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_srand(seed: u32) {
	php_random_mt19937_seed32(php_random_default_status().cast(), seed);
}
/* }}} */

/// php_random_default_engine()
#[inline(always)]
unsafe fn php_random_default_engine() -> php_random_algo_with_state {
	php_random_algo_with_state {
		algo: &raw const php_random_algo_mt19937,
		state: php_random_default_status(),
	}
}

/* {{{ php_mt_rand */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand() -> u32 {
	algo_generate(php_random_default_engine()).result as u32
}
/* }}} */

/* {{{ php_mt_rand_range */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand_range(min: zend_long, max: zend_long) -> zend_long {
	algo_range(php_random_default_engine(), min, max)
}
/* }}} */

/* {{{ php_mt_rand_common
 * rand() allows min > max, mt_rand does not */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand_common(min: zend_long, max: zend_long) -> zend_long {
	let s: *mut php_random_status_state_mt19937 = php_random_default_status().cast();

	if (*s).mode == MT_RAND_MT19937 {
		return php_mt_rand_range(min, max);
	}

	let r = algo_generate(php_random_default_engine()).result >> 1;

	/* This is an inlined version of the RAND_RANGE_BADSCALING macro that does not invoke UB when encountering
	 * (max - min) > ZEND_LONG_MAX.
	 */
	let offset = ((max as f64 - min as f64 + 1.0) * (r as f64 / (PHP_MT_RAND_MAX as f64 + 1.0))) as zend_ulong;

	offset.wrapping_add(min as zend_ulong) as zend_long
}
/* }}} */

/* {{{ Returns a value from the combined linear congruential generator */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_lcg_value(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	RETURN_DOUBLE!(return_value, php_combined_lcg());
}
/* }}} */

/* {{{ Seeds Mersenne Twister random number generator */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_mt_srand(execute_data: *mut zend_execute_data, _return_value: *mut zval) {
	let mut seed: zend_long = 0;
	let mut seed_is_null = true;
	let mut mode = MT_RAND_MT19937 as zend_long;
	let state = &raw mut RANDOM_G!(mt19937);

	ZEND_PARSE_PARAMETERS!(execute_data, 0, 2, {
		Z_PARAM_OPTIONAL();
		Z_PARAM_LONG_OR_NULL(&mut seed, &mut seed_is_null);
		Z_PARAM_LONG(&mut mode);
	});

	const MODE_PHP: zend_long = MT_RAND_PHP as zend_long;
	match mode {
		MODE_PHP => {
			(*state).mode = MT_RAND_PHP;
			zend_error(E_DEPRECATED as c_int, c"The MT_RAND_PHP variant of Mt19937 is deprecated".as_ptr());
		}
		_ => {
			(*state).mode = MT_RAND_MT19937;
		}
	}

	if seed_is_null {
		php_random_mt19937_seed_default(state);
	} else {
		php_random_mt19937_seed32(state, seed as u64 as u32);
	}
	RANDOM_G!(mt19937_seeded) = true;
}
/* }}} */

/* {{{ Returns a random number from Mersenne Twister */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_mt_rand(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let mut min: zend_long = 0;
	let mut max: zend_long = 0;
	let argc = ZEND_NUM_ARGS(execute_data);

	if argc == 0 {
		/* genrand_int31 in mt19937ar.c performs a right shift */
		RETURN_LONG!(return_value, (php_mt_rand() >> 1) as zend_long);
	}

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_LONG(&mut min);
		Z_PARAM_LONG(&mut max);
	});

	if max < min {
		zend_argument_value_error(2, c"must be greater than or equal to argument #1 ($min)".as_ptr());
		RETURN_THROWS!();
	}

	RETURN_LONG!(return_value, php_mt_rand_common(min, max));
}
/* }}} */

/* {{{ Returns the maximum value a random number from Mersenne Twister can have */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_mt_getrandmax(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	/*
	 * Melo: it could be 2^^32, but we only use 2^^31 to maintain
	 * compatibility with the previous php_rand
	 */
	RETURN_LONG!(return_value, PHP_MT_RAND_MAX); /* 2^^31 */
}
/* }}} */

/* {{{ Returns a random number from Mersenne Twister */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_rand(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let mut min: zend_long = 0;
	let mut max: zend_long = 0;
	let argc = ZEND_NUM_ARGS(execute_data);

	if argc == 0 {
		/* genrand_int31 in mt19937ar.c performs a right shift */
		RETURN_LONG!(return_value, (php_mt_rand() >> 1) as zend_long);
	}

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_LONG(&mut min);
		Z_PARAM_LONG(&mut max);
	});

	if max < min {
		RETURN_LONG!(return_value, php_mt_rand_common(max, min));
	}

	RETURN_LONG!(return_value, php_mt_rand_common(min, max));
}
/* }}} */

/* {{{ Return an arbitrary length of pseudo-random bytes as binary string */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_random_bytes(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let mut size: zend_long = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_LONG(&mut size);
	});

	if size < 1 {
		zend_argument_value_error(1, c"must be greater than 0".as_ptr());
		RETURN_THROWS!();
	}

	let bytes = zend_string_alloc(size as usize, false);

	if php_random_bytes_throw(ZSTR_VAL(bytes).cast(), size as usize) == FAILURE {
		zend_string_release_ex(bytes, false);
		RETURN_THROWS!();
	}

	*ZSTR_VAL(bytes).add(size as usize) = 0;

	RETURN_STR!(return_value, bytes);
}
/* }}} */

/* {{{ Return an arbitrary pseudo-random integer */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zif_random_int(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let mut min: zend_long = 0;
	let mut max: zend_long = 0;
	let mut result: zend_long = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_LONG(&mut min);
		Z_PARAM_LONG(&mut max);
	});

	if min > max {
		zend_argument_value_error(1, c"must be less than or equal to argument #2 ($max)".as_ptr());
		RETURN_THROWS!();
	}

	if php_random_int_throw(min, max, &mut result) == FAILURE {
		RETURN_THROWS!();
	}

	RETURN_LONG!(return_value, result);
}
/* }}} */

#[inline(always)]
unsafe fn fallback_seed_add<T>(c: *mut PHP_SHA1_CTX, p: *const T, l: usize) {
	/* Wrapper around PHP_SHA1Update allowing to pass
	 * arbitrary pointers without (unsigned char*) casts
	 * everywhere.
	 */
	PHP_SHA1Update(c, p.cast(), l);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_generate_fallback_seed_ex(state: *mut php_random_fallback_seed_state) -> u64 {
	/* Mix various values using SHA-1 as a PRF to obtain as
	 * much entropy as possible, hopefully generating an
	 * unpredictable and independent uint64_t. Nevertheless,
	 * the output of this function MUST NOT be treated as
	 * being cryptographically safe.
	 */
	let mut c = MaybeUninit::<PHP_SHA1_CTX>::uninit();
	let c = c.as_mut_ptr();
	let mut tv = timeval { tv_sec: 0, tv_usec: 0 };
	let mut pointer: *const c_void;
	let mut pid: pid_t;
	let mut buf: [c_char; 64 + 1];

	PHP_SHA1Init(c);
	if !(*state).initialized {
		/* Current time. */
		gettimeofday(&mut tv, null_mut());
		fallback_seed_add(c, &raw const tv, size_of_val(&tv));
		/* Various PIDs. */
		pid = getpid();
		fallback_seed_add(c, &raw const pid, size_of_val(&pid));
		pid = getppid();
		fallback_seed_add(c, &raw const pid, size_of_val(&pid));
		#[cfg(zts)]
		{
			let tid = tsrm_thread_id();
			fallback_seed_add(c, &raw const tid, size_of_val(&tid));
		}
		/* Pointer values to benefit from ASLR. */
		pointer = (&raw const state).cast();
		fallback_seed_add(c, &raw const pointer, size_of_val(&pointer));
		pointer = c.cast();
		fallback_seed_add(c, &raw const pointer, size_of_val(&pointer));
		/* Updated time. */
		gettimeofday(&mut tv, null_mut());
		fallback_seed_add(c, &raw const tv, size_of_val(&tv));
		/* Hostname. */
		buf = [0; 64 + 1];
		if gethostname(buf.as_mut_ptr(), size_of_val(&buf) - 1) == 0 {
			fallback_seed_add(c, buf.as_ptr(), core::ffi::CStr::from_ptr(buf.as_ptr()).count_bytes());
		}
		/* CSPRNG. */
		if php_random_bytes_silent(buf.as_mut_ptr().cast(), 16) == SUCCESS {
			fallback_seed_add(c, buf.as_ptr(), 16);
		}
		/* Updated time. */
		gettimeofday(&mut tv, null_mut());
		fallback_seed_add(c, &raw const tv, size_of_val(&tv));
	} else {
		/* Current time. */
		gettimeofday(&mut tv, null_mut());
		fallback_seed_add(c, &raw const tv, size_of_val(&tv));
		/* Previous state. */
		fallback_seed_add(c, &raw const (*state).seed, 20);
	}
	PHP_SHA1Final((&raw mut (*state).seed).cast(), c);
	(*state).initialized = true;

	let mut result: u64 = 0;

	for i in 0..size_of::<u64>() {
		result |= ((*state).seed[i] as u64) << (i * 8);
	}

	result
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_generate_fallback_seed() -> u64 {
	php_random_generate_fallback_seed_ex(&raw mut RANDOM_G!(fallback_seed_state))
}

/* {{{ PHP_GINIT_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_globals_ctor_random(globals: *mut zend_random_globals) {
	(*globals).fallback_seed_state.initialized = false;
}
/* }}} */

/// The part of the registration that is identical for all classes: `object_type` is the
/// struct that zend_object is embedded into.
macro_rules! init_object_handlers {
	($ce:expr, $handlers:ident, $object_type:ty, $create_object:ident, $free_obj:expr, $clone_obj:expr) => {
		(*$ce).__bindgen_anon_2.create_object = Some($create_object);
		(*$ce).default_object_handlers = &raw const $handlers;
		$handlers = *zend_get_std_object_handlers();
		$handlers.offset = offset_of!($object_type, std);
		$handlers.free_obj = $free_obj;
		$handlers.clone_obj = $clone_obj;
	};
}

/* {{{ PHP_MINIT_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_startup_random(_type: c_int, module_number: c_int) -> zend_result {
	/* Random\Engine */
	random_ce_Random_Engine = php_random_register_class_Random_Engine();

	/* Random\CryptoSafeEngine */
	random_ce_Random_CryptoSafeEngine = php_random_register_class_Random_CryptoSafeEngine(random_ce_Random_Engine);

	/* Random\RandomError */
	random_ce_Random_RandomError = php_random_register_class_Random_RandomError(zend_ce_error);

	/* Random\BrokenRandomEngineError */
	random_ce_Random_BrokenRandomEngineError = php_random_register_class_Random_BrokenRandomEngineError(random_ce_Random_RandomError);

	/* Random\RandomException */
	random_ce_Random_RandomException = php_random_register_class_Random_RandomException(zend_ce_exception);

	/* Random\Engine\Mt19937 */
	random_ce_Random_Engine_Mt19937 = php_random_register_class_Random_Engine_Mt19937(random_ce_Random_Engine);
	init_object_handlers!(
		random_ce_Random_Engine_Mt19937, random_engine_mt19937_object_handlers,
		php_random_engine, php_random_engine_mt19937_new,
		Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
	);

	/* Random\Engine\PcgOnseq128XslRr64 */
	random_ce_Random_Engine_PcgOneseq128XslRr64 = php_random_register_class_Random_Engine_PcgOneseq128XslRr64(random_ce_Random_Engine);
	init_object_handlers!(
		random_ce_Random_Engine_PcgOneseq128XslRr64, random_engine_pcgoneseq128xslrr64_object_handlers,
		php_random_engine, php_random_engine_pcgoneseq128xslrr64_new,
		Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
	);

	/* Random\Engine\Xoshiro256StarStar */
	random_ce_Random_Engine_Xoshiro256StarStar = php_random_register_class_Random_Engine_Xoshiro256StarStar(random_ce_Random_Engine);
	init_object_handlers!(
		random_ce_Random_Engine_Xoshiro256StarStar, random_engine_xoshiro256starstar_object_handlers,
		php_random_engine, php_random_engine_xoshiro256starstar_new,
		Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
	);

	/* Random\Engine\Secure */
	random_ce_Random_Engine_Secure = php_random_register_class_Random_Engine_Secure(random_ce_Random_CryptoSafeEngine);
	init_object_handlers!(
		random_ce_Random_Engine_Secure, random_engine_secure_object_handlers,
		php_random_engine, php_random_engine_secure_new,
		Some(php_random_engine_common_free_object), None
	);

	/* Random\Randomizer */
	random_ce_Random_Randomizer = php_random_register_class_Random_Randomizer();
	init_object_handlers!(
		random_ce_Random_Randomizer, random_randomizer_object_handlers,
		php_random_randomizer, php_random_randomizer_new,
		Some(randomizer_free_obj), None
	);

	/* Random\IntervalBoundary */
	random_ce_Random_IntervalBoundary = php_random_register_class_Random_IntervalBoundary();

	php_random_register_symbols(module_number);

	SUCCESS
}
/* }}} */

/* {{{ PHP_MSHUTDOWN_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_shutdown_random(_type: c_int, _module_number: c_int) -> zend_result {
	php_random_csprng_shutdown();

	SUCCESS
}
/* }}} */

/* {{{ PHP_RINIT_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_activate_random(_type: c_int, _module_number: c_int) -> zend_result {
	RANDOM_G!(combined_lcg_seeded) = false;
	RANDOM_G!(mt19937_seeded) = false;

	SUCCESS
}
/* }}} */
