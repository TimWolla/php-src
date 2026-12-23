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
*/

//! Fast ZPP. The type of the variable takes the place of the different Z_PARAM_*() macros and
//! `?` takes the place of the hidden control flow within them:
//!
//! ```ignore
//! let mut args = args.parse(1..=2)?;
//! let length: zend_long = args.required()?;
//! let seed: Option<zend_long> = args.optional(None)?;
//! ```

#![deny(unsafe_op_in_unsafe_fn)]

use crate::*;
use core::ffi::c_int;
use core::marker::PhantomData;
use core::ops::RangeInclusive;
use core::ptr::null_mut;

/// The arguments of the current call. They can be parsed only once: Doing so might replace
/// an argument, invalidating everything that was obtained from it.
pub struct Args<'a>(*mut zend_execute_data, PhantomData<&'a zend_execute_data>);

impl<'a> Args<'a> {
	/// # Safety
	/// `execute_data` must be the frame of an internal function that is running during 'a.
	#[inline]
	pub unsafe fn from_ptr(execute_data: *mut zend_execute_data) -> Self {
		Self(execute_data, PhantomData)
	}

	/// The call that the arguments belong to is running in the current thread.
	#[inline]
	pub fn php(&self) -> Php<'a> {
		unsafe { Php::assume() }
	}

	/// ZEND_NUM_ARGS()
	#[inline]
	pub fn len(&self) -> u32 {
		unsafe { (*self.0).num_args() }
	}

	/// ZEND_PARSE_PARAMETERS_NONE()
	#[inline]
	pub fn none(self) -> ZResult<()> {
		if self.len() != 0 {
			unsafe { zend_wrong_parameters_none_error() };
			return Err(Thrown::new(self.php()));
		}
		Ok(())
	}

	/// ZEND_PARSE_PARAMETERS_START(), the first `count.start()` arguments are required.
	#[inline]
	pub fn parse(self, count: RangeInclusive<u32>) -> ZResult<ArgsParser<'a>> {
		let (min, max, passed) = (*count.start(), *count.end(), self.len());
		if passed < min || passed > max {
			unsafe { zend_wrong_parameters_count_error(min, max) };
			return Err(Thrown::new(self.php()));
		}
		Ok(ArgsParser { args: self, min, max, passed, i: 0 })
	}
}

/// Returns the arguments one after the other.
pub struct ArgsParser<'a> {
	args: Args<'a>,
	min: u32,
	max: u32,
	passed: u32,
	i: u32,
}

impl<'a> ArgsParser<'a> {
	#[inline]
	pub fn required<T: FromArg<'a>>(&mut self) -> ZResult<T> {
		self.i += 1;
		assert!(self.i <= self.min, "This argument is not required");
		self.current()
	}

	/// The default is used if the argument was not passed. Everything after Z_PARAM_OPTIONAL
	/// is optional.
	#[inline]
	pub fn optional<T: FromArg<'a>>(&mut self, default: T) -> ZResult<T> {
		self.i += 1;
		assert!(self.i > self.min && self.i <= self.max, "This argument is not optional");
		if self.i > self.passed { Ok(default) } else { self.current() }
	}

	#[inline]
	fn current<T: FromArg<'a>>(&self) -> ZResult<T> {
		/* SAFETY: It was passed, see above. */
		let zv = unsafe { zend_execute_data::arg(self.args.0, self.i) };

		match T::from_arg(Arg { zv, num: self.i, frame: PhantomData }) {
			Some(value) => Ok(value),
			None => Err(wrong_parameter_error(self.args.php(), self.i, zv, T::expected(), T::NULLABLE)),
		}
	}
}

#[cold]
fn wrong_parameter_error(php: Php, num: u32, zv: *mut zval, expected: Expected, nullable: bool) -> Thrown {
	let mut class_name = null_mut();
	let (expected_type, expected_type_or_null) = match expected {
		Expected::Long => (Z_EXPECTED_LONG, Z_EXPECTED_LONG_OR_NULL),
		Expected::Double => (Z_EXPECTED_DOUBLE, Z_EXPECTED_DOUBLE_OR_NULL),
		Expected::Str => (Z_EXPECTED_STRING, Z_EXPECTED_STRING_OR_NULL),
		Expected::StrOrLong => (Z_EXPECTED_STRING_OR_LONG, Z_EXPECTED_STRING_OR_LONG_OR_NULL),
		Expected::Array => (Z_EXPECTED_ARRAY, Z_EXPECTED_ARRAY_OR_NULL),
		Expected::ObjectOf(class) => {
			class_name = unsafe { zend_string::val((*class.as_ptr()).name) };
			(Z_EXPECTED_CLASS, Z_EXPECTED_CLASS_OR_NULL)
		}
	};
	let expected_type = if nullable { expected_type_or_null } else { expected_type };

	unsafe { zend_wrong_parameter_error(num, class_name, expected_type, zv) };
	Thrown::new(php)
}

/// What to mention in the TypeError.
pub enum Expected {
	Long,
	Double,
	Str,
	StrOrLong,
	Array,
	ObjectOf(ClassEntry),
}

/// A type that an argument can be converted to. Implement it for a type of your own by means
/// of the methods of `Arg`. Option<T> accepts null in addition to T.
pub trait FromArg<'a>: Sized {
	const NULLABLE: bool = false;

	fn expected() -> Expected;

	/// None if the argument is invalid. This might have thrown an exception already.
	fn from_arg(arg: Arg<'a>) -> Option<Self>;
}

/// An argument that was passed. The caller owns a reference to the value for the duration of
/// the call, thus it is valid for 'a. The methods take the argument by value, because
/// converting it might replace it.
pub struct Arg<'a> {
	zv: *mut zval,
	num: u32,
	frame: PhantomData<&'a zend_execute_data>,
}

impl<'a> Arg<'a> {
	/// Z_PARAM_ZVAL
	#[inline]
	pub fn zval(&self) -> &'a zval {
		unsafe { &*self.zv }
	}

	#[inline]
	pub fn is_null(&self) -> bool {
		self.zval().is_null()
	}

	/// Z_PARAM_LONG
	#[inline]
	pub fn long(self) -> Option<zend_long> {
		if let Some(long) = self.zval().as_long() {
			return Some(long);
		}
		let mut long = 0;
		if unsafe { zend_parse_arg_long_slow(self.zv, &mut long, self.num) } { Some(long) } else { None }
	}

	/// Z_PARAM_DOUBLE
	#[inline]
	pub fn double(self) -> Option<f64> {
		if let Some(double) = self.zval().as_double() {
			return Some(double);
		}
		let double = unsafe { zend_parse_arg_double_slow(self.zv, self.num) };
		if double.is_nan() { None } else { Some(double) }
	}

	/// Z_PARAM_STR
	#[inline]
	pub fn str(self) -> Option<ZStr<'a>> {
		let str = match self.zval().as_string() {
			Some(str) => str,
			None => unsafe { zend_parse_arg_str_slow(self.zv, self.num) },
		};
		if str.is_null() { None } else { Some(unsafe { ZStr::from_ptr(str) }) }
	}

	/// Z_PARAM_STR_OR_LONG
	#[inline]
	pub fn str_or_long(self) -> Option<StrOrLong<'a>> {
		if let Some(str) = self.zval().as_string() {
			return Some(StrOrLong::Str(unsafe { ZStr::from_ptr(str) }));
		}
		if let Some(long) = self.zval().as_long() {
			return Some(StrOrLong::Long(long));
		}
		let (mut str, mut long) = (null_mut(), 0);
		if !unsafe { zend_parse_arg_str_or_long_slow(self.zv, &mut str, &mut long, self.num) } {
			return None;
		}
		Some(if str.is_null() { StrOrLong::Long(long) } else { StrOrLong::Str(unsafe { ZStr::from_ptr(str) }) })
	}

	/// Z_PARAM_ARRAY_HT
	#[inline]
	pub fn array(self) -> Option<ZArr<'a>> {
		self.zval().as_array().map(|ht| unsafe { ZArr::from_ptr(ht) })
	}

	/// Z_PARAM_OBJ_OF_CLASS
	#[inline]
	pub fn object_of(self, class: ClassEntry) -> Option<ZObj<'a>> {
		let object = self.zval().as_object()?;
		unsafe {
			if instanceof_function((*object).ce, class.as_ptr()) { Some(ZObj::from_ptr(object)) } else { None }
		}
	}

	/// Z_PARAM_ENUM, returns one of the generated ZEND_ENUM_* constants.
	#[inline]
	pub fn enum_case_id(self, class: ClassEntry) -> Option<c_int> {
		debug_assert!(unsafe { (*class.as_ptr()).ce_flags } & ZEND_ACC_ENUM != 0);
		let object = self.object_of(class)?.as_ptr();
		/* zend_enum_fetch_case_id() */
		Some(unsafe { (*container_of!(object, zend_enum_obj, std)).case_id })
	}
}

/// Every value is valid, including null.
impl<'a> FromArg<'a> for &'a zval {
	#[inline]
	fn expected() -> Expected {
		unreachable!()
	}

	#[inline]
	fn from_arg(arg: Arg<'a>) -> Option<Self> {
		Some(arg.zval())
	}
}

impl<'a, T: FromArg<'a>> FromArg<'a> for Option<T> {
	const NULLABLE: bool = true;

	#[inline]
	fn expected() -> Expected {
		T::expected()
	}

	#[inline]
	fn from_arg(arg: Arg<'a>) -> Option<Self> {
		if arg.is_null() { Some(None) } else { T::from_arg(arg).map(Some) }
	}
}

pub enum StrOrLong<'a> {
	Str(ZStr<'a>),
	Long(zend_long),
}

macro_rules! from_arg {
	($($type:ty => $expected:ident, $method:ident;)*) => { $(
		impl<'a> FromArg<'a> for $type {
			#[inline]
			fn expected() -> Expected {
				Expected::$expected
			}

			#[inline]
			fn from_arg(arg: Arg<'a>) -> Option<Self> {
				arg.$method()
			}
		}
	)* };
}

from_arg! {
	zend_long => Long, long;
	f64 => Double, double;
	ZStr<'a> => Str, str;
	StrOrLong<'a> => StrOrLong, str_or_long;
	ZArr<'a> => Array, array;
}
