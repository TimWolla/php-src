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

use crate::csprng;
use crate::engine_mt19937::{seed_default, seed32};
use crate::engine_secure::Secure;
use crate::php_random::*;
use crate::php_random_csprng::*;
use core::ffi::{CStr, c_int, c_uchar, c_void};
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

#[cold]
pub fn throw_range_attempts_exceeded() -> Thrown {
	unsafe { zend_throw_error(random_ce_Random_BrokenRandomEngineError, c"Failed to generate an acceptable random number in %d attempts".as_ptr(), PHP_RANDOM_RANGE_ATTEMPTS) };
	Thrown::new()
}

/// Returns 0 if an exception is thrown.
pub fn range32(engine: Engine, mut umax: u32) -> u32 {
	let mut result: u32;
	let mut total_size: usize;

	result = 0;
	total_size = 0;
	loop {
		let Ok(r) = engine.generate() else {
			return 0;
		};
		result |= (r.result as u32) << (total_size * 8);
		total_size += r.size;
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
			let _ = throw_range_attempts_exceeded();
			return 0;
		}

		result = 0;
		total_size = 0;
		loop {
			let Ok(r) = engine.generate() else {
				return 0;
			};
			result |= (r.result as u32) << (total_size * 8);
			total_size += r.size;
			if total_size >= size_of::<u32>() {
				break;
			}
		}
	}

	result % umax
}

/// Returns 0 if an exception is thrown.
pub fn range64(engine: Engine, mut umax: u64) -> u64 {
	let mut result: u64;
	let mut total_size: usize;

	result = 0;
	total_size = 0;
	loop {
		let Ok(r) = engine.generate() else {
			return 0;
		};
		result |= r.result << (total_size * 8);
		total_size += r.size;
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
			let _ = throw_range_attempts_exceeded();
			return 0;
		}

		result = 0;
		total_size = 0;
		loop {
			let Ok(r) = engine.generate() else {
				return 0;
			};
			result |= r.result << (total_size * 8);
			total_size += r.size;
			if total_size >= size_of::<u64>() {
				break;
			}
		}
	}

	result % umax
}

/* {{{ php_random_range */
pub fn range(engine: Engine, min: zend_long, max: zend_long) -> zend_long {
	let umax = (max as zend_ulong).wrapping_sub(min as zend_ulong);

	if umax as u64 > u32::MAX as u64 {
		return range64(engine, umax as u64).wrapping_add(min as u64) as zend_long;
	}

	(range32(engine, umax as u32) as zend_long).wrapping_add(min)
}
/* }}} */

/* The object handlers. These are inherently unsafe: They implement the contract between the
 * engine and an object by means of raw pointers. */

unsafe extern "C" fn php_random_engine_new<T: Algo>(ce: *mut zend_class_entry) -> *mut zend_object {
	unsafe { &raw mut (*engine_common_init(ce, T::ALGO)).std }
}

unsafe extern "C" fn php_random_randomizer_new(ce: *mut zend_class_entry) -> *mut zend_object {
	unsafe {
		let randomizer: *mut php_random_randomizer = zend_object_alloc(size_of::<php_random_randomizer>(), ce).cast();

		zend_object_std_init(&raw mut (*randomizer).std, ce);
		object_properties_init(&raw mut (*randomizer).std, ce);

		&raw mut (*randomizer).std
	}
}

unsafe extern "C" fn randomizer_free_obj(object: *mut zend_object) {
	unsafe {
		let randomizer = php_random_randomizer_from_obj(object);

		if (*randomizer).is_userland_algo {
			status_free((*randomizer).engine.state, false);
		}

		zend_object_std_dtor(&raw mut (*randomizer).std);
	}
}

pub unsafe fn status_alloc(algo: *const php_random_algo, persistent: bool) -> *mut c_void {
	unsafe { if (*algo).state_size > 0 { pecalloc!(1, (*algo).state_size, persistent) } else { null_mut() } }
}

unsafe fn status_copy(algo: *const php_random_algo, old_status: *mut c_void, new_status: *mut c_void) -> *mut c_void {
	unsafe { core::ptr::copy_nonoverlapping(old_status.cast::<u8>(), new_status.cast(), (*algo).state_size) };
	new_status
}

unsafe fn status_free(status: *mut c_void, persistent: bool) {
	unsafe { pefree!(status, persistent) };
}

unsafe fn engine_common_init(
	ce: *mut zend_class_entry,
	algo: *const php_random_algo,
) -> *mut php_random_engine {
	unsafe {
		let engine: *mut php_random_engine = zend_object_alloc(size_of::<php_random_engine>(), ce).cast();

		zend_object_std_init(&raw mut (*engine).std, ce);
		object_properties_init(&raw mut (*engine).std, ce);

		(*engine).engine = php_random_algo_with_state {
			algo,
			state: status_alloc(algo, false),
		};

		engine
	}
}

unsafe extern "C" fn engine_common_free_object(object: *mut zend_object) {
	unsafe {
		let engine = php_random_engine_from_obj(object);

		status_free((*engine).engine.state, false);
		zend_object_std_dtor(object);
	}
}

unsafe extern "C" fn engine_common_clone_object(object: *mut zend_object) -> *mut zend_object {
	unsafe {
		let old_engine = php_random_engine_from_obj(object);
		let ce = (*old_engine).std.ce;
		let new_engine = php_random_engine_from_obj(((*ce).__bindgen_anon_2.create_object.unwrap_unchecked())(ce));

		(*new_engine).engine.algo = (*old_engine).engine.algo;
		if !(*old_engine).engine.state.is_null() {
			(*new_engine).engine.state = status_copy((*old_engine).engine.algo, (*old_engine).engine.state, (*new_engine).engine.state);
		}

		zend_objects_clone_members(&raw mut (*new_engine).std, &raw mut (*old_engine).std);

		&raw mut (*new_engine).std
	}
}

/* {{{ php_random_default_status */
fn default_status() -> *mut php_random_status_state_mt19937 {
	/* SAFETY: Nothing in here runs userland code or calls back into this function. */
	unsafe {
		let state = &raw mut RANDOM_G!(mt19937);

		if !RANDOM_G!(mt19937_seeded) {
			(*state).mode = MT_RAND_MT19937;
			seed_default(&mut *state);
			RANDOM_G!(mt19937_seeded) = true;
		}

		state
	}
}
/* }}} */

/// php_random_default_engine()
#[inline(always)]
fn default_engine() -> Engine<'static> {
	unsafe {
		Engine::from_raw(php_random_algo_with_state {
			algo: &raw const php_random_algo_mt19937,
			state: default_status().cast(),
		})
	}
}

/* this is read-only, so it's ok */
static hexconvtab: [u8; 16] = *b"0123456789abcdef";

/* {{{ php_random_bin2hex_le */
/* stolen from standard/string.c */
pub fn bin2hex(ptr: &[u8]) -> ZString {
	let len = ptr.len();
	let mut str = ZStringBuilder::new(len * 2);

	for h in 0..len {
		/* force little endian */
		let j = if cfg!(target_endian = "big") { len - 1 - h } else { h };

		str.push([hexconvtab[(ptr[j] >> 4) as usize], hexconvtab[(ptr[j] & 15) as usize]]);
	}

	str.finish()
}
/* }}} */

/* {{{ php_random_hex2bin_le */
/* stolen from standard/string.c */
/// `dest` must have half the length of `hexstr`.
pub fn hex2bin(hexstr: &[u8], dest: &mut [u8]) -> bool {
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

	let len = hexstr.len() >> 1;
	assert!(dest.len() == len);

	for h in 0..len {
		/* force little endian */
		let j = if cfg!(target_endian = "big") { len - 1 - h } else { h };

		let Some(hi) = nibble(hexstr[2 * h]) else {
			return false;
		};
		let Some(lo) = nibble(hexstr[2 * h + 1]) else {
			return false;
		};
		dest[j] = (hi << 4) | lo;
	}

	true
}
/* }}} */

/* {{{ php_combined_lcg */
fn combined_lcg() -> f64 {
	if unsafe { !RANDOM_G!(combined_lcg_seeded) } {
		let seed: u64 = php_random_value_silent().unwrap_or_else(|_| generate_fallback_seed());

		unsafe {
			RANDOM_G!(combined_lcg) = [(seed & 0xffffffff) as i32, (seed >> 32) as i32];
			RANDOM_G!(combined_lcg_seeded) = true;
		}
	}

	/* SAFETY: No other function that accesses it is called below. */
	let state = unsafe { &mut *&raw mut RANDOM_G!(combined_lcg) };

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
	state[0] = PHP_COMBINED_LCG_MODMULT(53668, 40014, 12211, 2147483563, state[0]);
	/* state[1] = (state[1] * 40692) % 2147483399; */
	state[1] = PHP_COMBINED_LCG_MODMULT(52774, 40692, 3791, 2147483399, state[1]);

	let mut z = state[0] - state[1];
	if z < 1 {
		z += 2147483562;
	}

	z as u64 as f64 * 4.656613e-10
}
/* }}} */

/* {{{ php_mt_rand */
fn mt_rand() -> u32 {
	/* Mt19937 never throws. */
	default_engine().generate().map_or(0, |result| result.result as u32)
}
/* }}} */

/* {{{ php_mt_rand_range */
fn mt_rand_range(min: zend_long, max: zend_long) -> zend_long {
	range(default_engine(), min, max)
}
/* }}} */

/// This is an inlined version of the RAND_RANGE_BADSCALING macro that does not invoke UB when encountering
/// (max - min) > ZEND_LONG_MAX.
#[inline(always)]
pub fn range_badscaling(r: u64, min: zend_long, max: zend_long) -> zend_long {
	let offset = ((max as f64 - min as f64 + 1.0) * (r as f64 / (PHP_MT_RAND_MAX as f64 + 1.0))) as zend_ulong;

	offset.wrapping_add(min as zend_ulong) as zend_long
}

/* {{{ php_mt_rand_common
 * rand() allows min > max, mt_rand does not */
fn mt_rand_common(min: zend_long, max: zend_long) -> zend_long {
	if default_engine().mt19937_mode() == Some(MT_RAND_MT19937) {
		return mt_rand_range(min, max);
	}

	range_badscaling((mt_rand() >> 1) as u64, min, max)
}
/* }}} */

/* {{{ Returns a value from the combined linear congruential generator */
PHP_FUNCTION! {
	fn zif_lcg_value(args: Args) -> f64 {
		args.none()?;

		Ok(combined_lcg())
	}
}
/* }}} */

/* {{{ Seeds Mersenne Twister random number generator */
PHP_FUNCTION! {
	fn zif_mt_srand(args: Args) -> () {
		let mut seed: Option<zend_long> = None;
		let mut mode = MT_RAND_MT19937 as zend_long;

		PARSE_ARGS!(args, 0, 2, {
			Z_PARAM_OPTIONAL();
			Z_PARAM_LONG_OR_NULL(&mut seed);
			Z_PARAM_LONG(&mut mode);
		})?;

		const MODE_PHP: zend_long = MT_RAND_PHP as zend_long;
		match mode {
			MODE_PHP => {
				unsafe { RANDOM_G!(mt19937).mode = MT_RAND_PHP };
				/* Might run userland code. */
				deprecated(c"The MT_RAND_PHP variant of Mt19937 is deprecated");
			}
			_ => {
				unsafe { RANDOM_G!(mt19937).mode = MT_RAND_MT19937 };
			}
		}

		/* SAFETY: Seeding does not run userland code and does not access the default state. */
		let state = unsafe { &mut *&raw mut RANDOM_G!(mt19937) };
		match seed {
			None => seed_default(state),
			Some(seed) => seed32(state, seed as u64 as u32),
		}
		unsafe { RANDOM_G!(mt19937_seeded) = true };

		Ok(())
	}
}
/* }}} */

/* {{{ Returns a random number from Mersenne Twister */
PHP_FUNCTION! {
	fn zif_mt_rand(args: Args) -> zend_long {
		let mut min: zend_long = 0;
		let mut max: zend_long = 0;

		if args.len() == 0 {
			/* genrand_int31 in mt19937ar.c performs a right shift */
			return Ok((mt_rand() >> 1) as zend_long);
		}

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_LONG(&mut min);
			Z_PARAM_LONG(&mut max);
		})?;

		if max < min {
			return Err(argument_value_error(2, c"must be greater than or equal to argument #1 ($min)"));
		}

		Ok(mt_rand_common(min, max))
	}
}
/* }}} */

/* {{{ Returns the maximum value a random number from Mersenne Twister can have */
PHP_FUNCTION! {
	fn zif_mt_getrandmax(args: Args) -> zend_long {
		args.none()?;

		/*
		 * Melo: it could be 2^^32, but we only use 2^^31 to maintain
		 * compatibility with the previous php_rand
		 */
		Ok(PHP_MT_RAND_MAX) /* 2^^31 */
	}
}
/* }}} */

/* {{{ Returns a random number from Mersenne Twister */
PHP_FUNCTION! {
	fn zif_rand(args: Args) -> zend_long {
		let mut min: zend_long = 0;
		let mut max: zend_long = 0;

		if args.len() == 0 {
			/* genrand_int31 in mt19937ar.c performs a right shift */
			return Ok((mt_rand() >> 1) as zend_long);
		}

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_LONG(&mut min);
			Z_PARAM_LONG(&mut max);
		})?;

		if max < min {
			return Ok(mt_rand_common(max, min));
		}

		Ok(mt_rand_common(min, max))
	}
}
/* }}} */

/* {{{ Return an arbitrary length of pseudo-random bytes as binary string */
PHP_FUNCTION! {
	fn zif_random_bytes(args: Args) -> ZString {
		let mut size: zend_long = 0;

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_LONG(&mut size);
		})?;

		if size < 1 {
			return Err(argument_value_error(1, c"must be greater than 0"));
		}

		let mut bytes = ZStringBuilder::new(size as usize);

		/* SAFETY: Everything is initialized on success. */
		unsafe { bytes.fill_with(php_random_bytes_throw) }?;

		Ok(bytes.finish())
	}
}
/* }}} */

/* {{{ Return an arbitrary pseudo-random integer */
PHP_FUNCTION! {
	fn zif_random_int(args: Args) -> zend_long {
		let mut min: zend_long = 0;
		let mut max: zend_long = 0;

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_LONG(&mut min);
			Z_PARAM_LONG(&mut max);
		})?;

		if min > max {
			return Err(argument_value_error(1, c"must be less than or equal to argument #2 ($max)"));
		}

		php_random_int_throw(min, max)
	}
}
/* }}} */

struct Sha1(MaybeUninit<PHP_SHA1_CTX>);

impl Sha1 {
	fn new() -> Self {
		let mut context = MaybeUninit::uninit();
		unsafe { PHP_SHA1Init(context.as_mut_ptr()) };
		Self(context)
	}

	fn update(&mut self, bytes: &[u8]) {
		unsafe { PHP_SHA1Update(self.0.as_mut_ptr(), bytes.as_ptr(), bytes.len()) };
	}

	fn update_time(&mut self) {
		let mut tv = timeval { tv_sec: 0, tv_usec: 0 };
		unsafe { gettimeofday(&mut tv, null_mut()) };
		self.update(&tv.tv_sec.to_ne_bytes());
		self.update(&tv.tv_usec.to_ne_bytes());
	}

	fn finish(mut self) -> [u8; 20] {
		let mut digest = [0; 20];
		unsafe { PHP_SHA1Final(digest.as_mut_ptr(), self.0.as_mut_ptr()) };
		digest
	}
}

pub fn generate_fallback_seed_ex(state: &mut php_random_fallback_seed_state) -> u64 {
	/* Mix various values using SHA-1 as a PRF to obtain as
	 * much entropy as possible, hopefully generating an
	 * unpredictable and independent uint64_t. Nevertheless,
	 * the output of this function MUST NOT be treated as
	 * being cryptographically safe.
	 */
	let mut c = Sha1::new();

	if !state.initialized {
		/* Current time. */
		c.update_time();
		/* Various PIDs. */
		c.update(&unsafe { getpid() }.to_ne_bytes());
		c.update(&unsafe { getppid() }.to_ne_bytes());
		#[cfg(zts)]
		c.update(&(unsafe { tsrm_thread_id() } as usize).to_ne_bytes());
		/* Pointer values to benefit from ASLR. */
		let pointer = (&raw const *state).addr();
		c.update(&pointer.to_ne_bytes());
		let pointer = (&raw const c).addr();
		c.update(&pointer.to_ne_bytes());
		/* Updated time. */
		c.update_time();
		/* Hostname. */
		let mut buf: [u8; 64 + 1] = [0; 64 + 1];
		if unsafe { gethostname(buf.as_mut_ptr().cast(), buf.len() - 1) } == 0 {
			if let Ok(hostname) = CStr::from_bytes_until_nul(&buf) {
				c.update(hostname.to_bytes());
			}
		}
		/* CSPRNG. */
		if let Ok(bytes) = php_random_value_silent::<[u8; 16]>() {
			c.update(&bytes);
		}
		/* Updated time. */
		c.update_time();
	} else {
		/* Current time. */
		c.update_time();
		/* Previous state. */
		c.update(&state.seed);
	}
	state.seed = c.finish();
	state.initialized = true;

	let mut result: u64 = 0;

	for i in 0..size_of::<u64>() {
		result |= (state.seed[i] as u64) << (i * 8);
	}

	result
}

pub fn generate_fallback_seed() -> u64 {
	/* SAFETY: It is not accessed by anything else that is called there. */
	generate_fallback_seed_ex(unsafe { &mut *&raw mut RANDOM_G!(fallback_seed_state) })
}

/* {{{ PHP_GINIT_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_globals_ctor_random(globals: *mut zend_random_globals) {
	unsafe { (*globals).fallback_seed_state.initialized = false };
}
/* }}} */

/// The part of the registration that is identical for all classes: `object_type` is the
/// struct that zend_object is embedded into.
macro_rules! init_object_handlers {
	($ce:expr, $handlers:ident, $object_type:ty, $create_object:expr, $free_obj:expr, $clone_obj:expr) => {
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
	/* SAFETY: There is a single thread only and no PHP code is running yet. */
	unsafe {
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
			php_random_engine, php_random_engine_new::<php_random_status_state_mt19937>,
			Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
		);

		/* Random\Engine\PcgOnseq128XslRr64 */
		random_ce_Random_Engine_PcgOneseq128XslRr64 = php_random_register_class_Random_Engine_PcgOneseq128XslRr64(random_ce_Random_Engine);
		init_object_handlers!(
			random_ce_Random_Engine_PcgOneseq128XslRr64, random_engine_pcgoneseq128xslrr64_object_handlers,
			php_random_engine, php_random_engine_new::<php_random_status_state_pcgoneseq128xslrr64>,
			Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
		);

		/* Random\Engine\Xoshiro256StarStar */
		random_ce_Random_Engine_Xoshiro256StarStar = php_random_register_class_Random_Engine_Xoshiro256StarStar(random_ce_Random_Engine);
		init_object_handlers!(
			random_ce_Random_Engine_Xoshiro256StarStar, random_engine_xoshiro256starstar_object_handlers,
			php_random_engine, php_random_engine_new::<php_random_status_state_xoshiro256starstar>,
			Some(php_random_engine_common_free_object), Some(php_random_engine_common_clone_object)
		);

		/* Random\Engine\Secure */
		random_ce_Random_Engine_Secure = php_random_register_class_Random_Engine_Secure(random_ce_Random_CryptoSafeEngine);
		init_object_handlers!(
			random_ce_Random_Engine_Secure, random_engine_secure_object_handlers,
			php_random_engine, php_random_engine_new::<Secure>,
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
	}

	SUCCESS
}
/* }}} */

/* {{{ PHP_MSHUTDOWN_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_shutdown_random(_type: c_int, _module_number: c_int) -> zend_result {
	csprng::shutdown();

	SUCCESS
}
/* }}} */

/* {{{ PHP_RINIT_FUNCTION */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_activate_random(_type: c_int, _module_number: c_int) -> zend_result {
	unsafe {
		RANDOM_G!(combined_lcg_seeded) = false;
		RANDOM_G!(mt19937_seeded) = false;
	}

	SUCCESS
}
/* }}} */

/* The C API */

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
pub unsafe extern "C" fn php_random_range32(engine: php_random_algo_with_state, umax: u32) -> u32 {
	range32(unsafe { Engine::from_raw(engine) }, umax)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_range64(engine: php_random_algo_with_state, umax: u64) -> u64 {
	range64(unsafe { Engine::from_raw(engine) }, umax)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_range(engine: php_random_algo_with_state, min: zend_long, max: zend_long) -> zend_long {
	range(unsafe { Engine::from_raw(engine) }, min, max)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_alloc(algo: *const php_random_algo, persistent: bool) -> *mut c_void {
	unsafe { status_alloc(algo, persistent) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_copy(
	algo: *const php_random_algo,
	old_status: *mut c_void,
	new_status: *mut c_void,
) -> *mut c_void {
	unsafe { status_copy(algo, old_status, new_status) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_status_free(status: *mut c_void, persistent: bool) {
	unsafe { status_free(status, persistent) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_init(
	ce: *mut zend_class_entry,
	algo: *const php_random_algo,
) -> *mut php_random_engine {
	unsafe { engine_common_init(ce, algo) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_free_object(object: *mut zend_object) {
	unsafe { engine_common_free_object(object) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_engine_common_clone_object(object: *mut zend_object) -> *mut zend_object {
	unsafe { engine_common_clone_object(object) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_default_algo() -> *const php_random_algo {
	&raw const php_random_algo_mt19937
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_default_status() -> *mut c_void {
	default_status().cast()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bin2hex_le(ptr: *const c_void, len: usize) -> *mut zend_string {
	bin2hex(unsafe { core::slice::from_raw_parts(ptr.cast(), len) }).into_raw()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_hex2bin_le(hexstr: *mut zend_string, dest: *mut c_void) -> bool {
	unsafe {
		let hexstr = ZStr::from_ptr(hexstr).as_bytes();
		hex2bin(hexstr, core::slice::from_raw_parts_mut(dest.cast(), hexstr.len() >> 1))
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_combined_lcg() -> f64 {
	combined_lcg()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_srand(seed: u32) {
	seed32(unsafe { &mut *default_status() }, seed);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand() -> u32 {
	mt_rand()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand_range(min: zend_long, max: zend_long) -> zend_long {
	mt_rand_range(min, max)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_mt_rand_common(min: zend_long, max: zend_long) -> zend_long {
	mt_rand_common(min, max)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_generate_fallback_seed_ex(state: *mut php_random_fallback_seed_state) -> u64 {
	generate_fallback_seed_ex(unsafe { &mut *state })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_generate_fallback_seed() -> u64 {
	generate_fallback_seed()
}
