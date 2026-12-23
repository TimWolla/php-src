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
   |          Sascha Schumann <sascha@schumann.cx>                        |
   |          Pedro Melo <melo@ip.pt>                                     |
   |          Sterling Hughes <sterling@php.net>                          |
   |          Sammy Kaye Powers <me@sammyk.me>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   |                                                                      |
   | Based on code from: Richard J. Wagner <rjwagner@writeme.com>         |
   |                     Makoto Matsumoto <matumoto@math.keio.ac.jp>      |
   |                     Takuji Nishimura                                 |
   |                     Shawn Cokus <Cokus@math.washington.edu>          |
   |                     David Blackman                                   |
   |                     Sebastiano Vigna <vigna@acm.org>                 |
   |                     Melissa O'Neill <oneill@pcg-random.org>          |
   +----------------------------------------------------------------------+
*/

//! Macros and inline functions of php_random.h.

use crate::random::{bin2hex, hex2bin, range};
use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{NonNull, null_mut};
use zend::*;

pub const PHP_MT_RAND_MAX: zend_long = PHP_RUST_PHP_MT_RAND_MAX as zend_long; /* (1<<31) - 1 */

pub unsafe fn php_random_engine_from_obj(object: *mut zend_object) -> *mut php_random_engine {
	unsafe { container_of!(object, php_random_engine, std) }
}

pub unsafe fn php_random_randomizer_from_obj(
	object: *mut zend_object,
) -> *mut php_random_randomizer {
	unsafe { container_of!(object, php_random_randomizer, std) }
}

/// RANDOM_G(): `(*globals()).mt19937`
#[cfg(not(zts))]
#[inline(always)]
pub fn globals() -> *mut zend_random_globals {
	&raw mut random_globals
}

/// RANDOM_G(): `(*globals()).mt19937`
#[cfg(zts)]
#[inline(always)]
pub fn globals() -> *mut zend_random_globals {
	unsafe { tsrmg_bulk(random_globals_id).cast() }
}

/* Safe wrappers without an equivalent in C. */

/// An engine that is ready to use, i.e. `state` belongs to `algo`. It is a pair of pointers
/// just like in C: A userland engine might call back into the same Randomizer, thus this
/// must not contain a mutable reference to the state.
#[derive(Clone, Copy)]
pub struct Engine<'a>(php_random_algo_with_state, PhantomData<&'a c_void>);

impl Engine<'_> {
	/// # Safety
	/// `engine.state` must be a valid state for `engine.algo` during '_.
	#[inline(always)]
	pub unsafe fn from_raw(engine: php_random_algo_with_state) -> Self {
		Self(engine, PhantomData)
	}

	/// `engine.algo->generate(engine.state)`, including the check for EG(exception).
	#[inline(always)]
	pub fn generate(self) -> ZResult<php_random_result> {
		let result = unsafe { ((*self.0.algo).generate.unwrap_unchecked())(self.0.state) };
		check_exception()?;
		Ok(result)
	}

	/// `engine.algo->range(engine.state, min, max)`, including the check for EG(exception).
	#[inline(always)]
	pub fn range(self, min: zend_long, max: zend_long) -> ZResult<zend_long> {
		let result = unsafe { ((*self.0.algo).range.unwrap_unchecked())(self.0.state, min, max) };
		check_exception()?;
		Ok(result)
	}

	/// None if the engine is not able to be serialized. Otherwise returns whether
	/// `engine.algo->serialize(engine.state, data)` was successful.
	#[inline(always)]
	pub fn serialize(self, data: &mut ZArray) -> Option<bool> {
		unsafe { Some(((*self.0.algo).serialize?)(self.0.state, data.as_ptr())) }
	}

	/// `engine.algo->unserialize(engine.state, data)`
	#[inline(always)]
	pub fn unserialize(self, data: ZArr) -> bool {
		unsafe {
			match (*self.0.algo).unserialize {
				Some(unserialize) => unserialize(self.0.state, data.as_ptr()),
				None => false,
			}
		}
	}

	/// The mode if this is a Mt19937 engine.
	#[inline(always)]
	pub fn mt19937_mode(self) -> Option<php_random_mt19937_mode> {
		if core::ptr::eq(self.0.algo, <php_random_status_state_mt19937 as Algo>::ALGO) {
			Some(unsafe { (*self.0.state.cast::<php_random_status_state_mt19937>()).mode })
		} else {
			None
		}
	}

	/// php_array_data_shuffle()
	pub fn shuffle_array(self, array: &mut ZArray) -> ZResult<()> {
		if unsafe { php_array_data_shuffle(self.0, array.as_mut_ptr()) } { Ok(()) } else { Err(Thrown::new()) }
	}

	/// php_binary_string_shuffle()
	pub fn shuffle_bytes(self, bytes: &mut [u8]) -> ZResult<()> {
		if unsafe { php_binary_string_shuffle(self.0, bytes.as_mut_ptr().cast(), bytes.len() as zend_long) } {
			Ok(())
		} else {
			Err(Thrown::new())
		}
	}

	/// php_array_pick_keys()
	pub fn pick_array_keys(self, input: ZArr, num_req: zend_long) -> ZResult<ZVal> {
		let mut retval = ZVal::null();
		if unsafe { php_array_pick_keys(self.0, input.as_zval().as_mut_ptr(), num_req, retval.as_mut_ptr(), false) } {
			Ok(retval)
		} else {
			Err(Thrown::new())
		}
	}
}

/// The state of a native engine.
///
/// # Safety
/// `ALGO` must be the result of `php_random_algo_for::<Self>()` or
/// `php_random_algo_serializable_for::<Self>()` and must be used only for `Self`. All-zero
/// must be a valid value.
pub unsafe trait Algo: Sized + 'static {
	const ALGO: &'static php_random_algo;

	fn generate(&mut self) -> php_random_result;

	#[inline(always)]
	fn range(engine: Engine, min: zend_long, max: zend_long) -> zend_long {
		range(engine, min, max)
	}
}

pub trait SerializableAlgo: Algo {
	fn serialize(&self, data: &mut ZArrMut) -> bool;
	fn unserialize(&mut self, data: ZArr) -> bool;
}

/// # Safety
/// `state` must be a valid `T` that is not used otherwise during 'a. It might be null if
/// T is zero-sized.
#[inline(always)]
unsafe fn state_mut<'a, T: Algo>(state: *mut c_void) -> &'a mut T {
	unsafe { if size_of::<T>() == 0 { NonNull::dangling().as_mut() } else { &mut *state.cast() } }
}

/// Generates the C functions of a `php_random_algo`.
pub const fn php_random_algo_for<T: Algo>() -> php_random_algo {
	unsafe extern "C" fn generate<T: Algo>(state: *mut c_void) -> php_random_result {
		unsafe { state_mut::<T>(state) }.generate()
	}

	unsafe extern "C" fn range<T: Algo>(state: *mut c_void, min: zend_long, max: zend_long) -> zend_long {
		T::range(unsafe { Engine::from_raw(php_random_algo_with_state { algo: T::ALGO, state }) }, min, max)
	}

	php_random_algo {
		state_size: size_of::<T>(),
		generate: Some(generate::<T>),
		range: Some(range::<T>),
		serialize: None,
		unserialize: None,
	}
}

pub const fn php_random_algo_serializable_for<T: SerializableAlgo>() -> php_random_algo {
	unsafe extern "C" fn serialize<T: SerializableAlgo>(state: *mut c_void, data: *mut HashTable) -> bool {
		unsafe { state_mut::<T>(state).serialize(&mut ZArrMut::from_ptr(data)) }
	}

	unsafe extern "C" fn unserialize<T: SerializableAlgo>(state: *mut c_void, data: *mut HashTable) -> bool {
		unsafe { state_mut::<T>(state).unserialize(ZArr::from_ptr(data)) }
	}

	php_random_algo {
		serialize: Some(serialize::<T>),
		unserialize: Some(unserialize::<T>),
		..php_random_algo_for::<T>()
	}
}

/// $this in the methods of a specific native engine.
pub struct EngineThis<'a, T>(*mut php_random_engine, PhantomData<&'a mut T>);

impl<T: Algo> FromThis for EngineThis<'_, T> {
	#[inline(always)]
	unsafe fn from_this(object: *mut zend_object) -> Self {
		Self(unsafe { php_random_engine_from_obj(object) }, PhantomData)
	}
}

impl<'a, T: Algo> EngineThis<'a, T> {
	/// Consumes self, because there must not be more than one mutable reference. For the
	/// same reason the result must not be held while userland code runs.
	#[inline(always)]
	pub fn state(self) -> &'a mut T {
		unsafe {
			let engine = (*self.0).engine;
			assert!(core::ptr::eq(engine.algo, T::ALGO));
			state_mut(engine.state)
		}
	}
}

/// $this in the methods that are shared by the native engines.
pub struct AnyEngineThis(*mut php_random_engine);

impl FromThis for AnyEngineThis {
	#[inline(always)]
	unsafe fn from_this(object: *mut zend_object) -> Self {
		Self(unsafe { php_random_engine_from_obj(object) })
	}
}

impl AnyEngineThis {
	#[inline(always)]
	pub fn engine(&self) -> Engine<'_> {
		unsafe { Engine::from_raw((*self.0).engine) }
	}

	#[inline(always)]
	pub fn std(&self) -> ZObj<'_> {
		unsafe { ZObj::from_ptr(&raw mut (*self.0).std) }
	}

	#[cold]
	pub fn throw_invalid_serialization_data(&self) -> Thrown {
		unsafe { zend_throw_exception_ex(null_mut(), 0, c"Invalid serialization data for %pS object".as_ptr(), (*(*self.0).std.ce).name) };
		Thrown::new()
	}
}

/// $this in the methods of Random\Randomizer.
pub struct Randomizer(*mut php_random_randomizer);

impl FromThis for Randomizer {
	#[inline(always)]
	unsafe fn from_this(object: *mut zend_object) -> Self {
		Self(unsafe { php_random_randomizer_from_obj(object) })
	}
}

impl Randomizer {
	/// C would crash if there is no engine. This is possible if a method is called while
	/// the object is still being unserialized.
	#[inline(always)]
	pub fn engine(&self) -> Engine<'_> {
		unsafe {
			let engine = (*self.0).engine;
			assert!(!engine.algo.is_null(), "Random\\Randomizer is not initialized");
			Engine::from_raw(engine)
		}
	}

	#[inline(always)]
	pub fn std(&self) -> ZObj<'_> {
		unsafe { ZObj::from_ptr(&raw mut (*self.0).std) }
	}

	#[inline(always)]
	pub fn as_ptr(&self) -> *mut php_random_randomizer {
		self.0
	}
}

macro_rules! class_entries {
	($($name:ident => $variable:ident),* $(,)?) => { $(
		#[inline(always)]
		pub fn $name() -> ClassEntry {
			/* SAFETY: Assigned during MINIT, i.e. before any code of this extension runs. */
			unsafe { ClassEntry::from_ptr($variable) }
		}
	)* };
}

class_entries! {
	RandomizerClass => random_ce_Random_Randomizer,
	EngineClass => random_ce_Random_Engine,
	SecureClass => random_ce_Random_Engine_Secure,
	IntervalBoundaryClass => random_ce_Random_IntervalBoundary,
	RandomException => random_ce_Random_RandomException,
	BrokenRandomEngineError => random_ce_Random_BrokenRandomEngineError,
}

/// An argument that is an instance of Random\Engine.
pub struct EngineObject<'a>(pub ZObj<'a>);

impl<'a> FromArg<'a> for EngineObject<'a> {
	#[inline(always)]
	fn expected() -> Expected {
		Expected::ObjectOf(EngineClass())
	}

	#[inline(always)]
	fn from_arg(arg: Arg<'a>) -> Option<Self> {
		arg.object_of(EngineClass()).map(Self)
	}
}

/// Random\IntervalBoundary
#[derive(Clone, Copy)]
pub enum IntervalBoundary {
	ClosedOpen,
	ClosedClosed,
	OpenClosed,
	OpenOpen,
}

impl FromArg<'_> for IntervalBoundary {
	#[inline(always)]
	fn expected() -> Expected {
		Expected::ObjectOf(IntervalBoundaryClass())
	}

	#[inline(always)]
	fn from_arg(arg: Arg) -> Option<Self> {
		Some(match arg.enum_case_id(IntervalBoundaryClass())? as zend_enum_Random_IntervalBoundary {
			ZEND_ENUM_Random_IntervalBoundary_ClosedOpen => Self::ClosedOpen,
			ZEND_ENUM_Random_IntervalBoundary_ClosedClosed => Self::ClosedClosed,
			ZEND_ENUM_Random_IntervalBoundary_OpenClosed => Self::OpenClosed,
			ZEND_ENUM_Random_IntervalBoundary_OpenOpen => Self::OpenOpen,
			_ => unreachable!(),
		})
	}
}

/// php_random_bin2hex_le()
pub fn bin2hex_le<T: Pod>(value: &T) -> ZString {
	bin2hex(value.as_bytes())
}

/// php_random_hex2bin_le(), including the check of the length.
pub fn hex2bin_le<T: Pod>(hexstr: ZStr, dest: &mut T) -> bool {
	hexstr.as_bytes().len() == 2 * size_of::<T>() && hex2bin(hexstr.as_bytes(), dest.as_bytes_mut())
}
