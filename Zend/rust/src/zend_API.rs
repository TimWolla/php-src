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

use crate::*;
use core::ffi::{c_char, c_int, c_void};
use core::ptr::{null, null_mut};

pub use crate::zend_globals_macros::executor_globals as EG_ptr;
#[cfg(zts)]
pub use crate::zend_globals_macros::TSRMG_BULK;

/* Return values. "return_value" is passed explicitly, because macros are hygienic. */

#[macro_export]
macro_rules! RETURN_LONG {
	($return_value:ident, $l:expr) => {{ $crate::ZVAL_LONG($return_value, $l); return; }};
}

#[macro_export]
macro_rules! RETURN_DOUBLE {
	($return_value:ident, $d:expr) => {{ $crate::ZVAL_DOUBLE($return_value, $d); return; }};
}

#[macro_export]
macro_rules! RETURN_STR {
	($return_value:ident, $s:expr) => {{ $crate::ZVAL_STR($return_value, $s); return; }};
}

#[macro_export]
macro_rules! RETURN_NEW_STR {
	($return_value:ident, $s:expr) => {{ $crate::ZVAL_NEW_STR($return_value, $s); return; }};
}

#[macro_export]
macro_rules! RETURN_STR_COPY {
	($return_value:ident, $s:expr) => {{ $crate::ZVAL_STR_COPY($return_value, $s); return; }};
}

#[macro_export]
macro_rules! RETURN_THROWS {
	() => {{ $crate::ZEND_ASSERT!(!$crate::EG!(exception).is_null()); return; }};
}

/* Helpers */

#[inline(always)]
pub unsafe fn array_init(z: *mut zval) {
	ZVAL_ARR(z, _zend_new_array_0());
}

#[inline(always)]
pub unsafe fn ZEND_THIS(execute_data: *mut zend_execute_data) -> *mut zval {
	&raw mut (*execute_data).This
}

#[inline(always)]
pub unsafe fn ZEND_NUM_ARGS(execute_data: *const zend_execute_data) -> u32 {
	(*execute_data).This.u2.num_args
}

/// Arguments are numbered starting at 1.
#[inline(always)]
pub unsafe fn ZEND_CALL_ARG(call: *mut zend_execute_data, n: u32) -> *mut zval {
	let frame_slot = size_of::<zend_execute_data>().div_ceil(size_of::<zval>());

	call.cast::<zval>().add(frame_slot + n as usize - 1)
}

#[inline(always)]
pub unsafe fn instanceof_function(
	instance_ce: *const zend_class_entry,
	ce: *const zend_class_entry,
) -> bool {
	instance_ce == ce || instanceof_function_slow(instance_ce, ce)
}

#[inline(always)]
pub unsafe fn zend_call_known_instance_method_with_0_params(
	func: *mut zend_function,
	this_ptr: *mut zend_object,
	retval_ptr: *mut zval,
) {
	zend_call_known_function_ex(func, this_ptr, (*this_ptr).ce, retval_ptr, 0, null_mut(), null_mut(), 0);
}

/// The exported function is a wrapper around the inline function in C.
#[inline(always)]
pub unsafe fn zend_std_get_properties_ex(object: *mut zend_object) -> *mut HashTable {
	zend_std_get_properties(object)
}

#[inline(always)]
pub unsafe fn zend_hash_num_elements(ht: *const HashTable) -> u32 {
	(*ht).nNumOfElements
}

#[inline(always)]
pub unsafe fn zend_hash_str_find_ptr(
	ht: *const HashTable,
	str: *const c_char,
	len: usize,
) -> *mut c_void {
	let zv = zend_hash_str_find(ht, str, len);
	if zv.is_null() { null_mut() } else { Z_PTR_P(zv) }
}

/* Fast ZPP */

/// The local variables of ZEND_PARSE_PARAMETERS_START(). Each Z_PARAM_*() method returns
/// false in the cases where the C macro does a `break`: Either because an optional
/// parameter was not passed or because `expected_type` was set to indicate an error.
#[doc(hidden)]
pub struct ZendParseParameters {
	min_num_args: u32,
	max_num_args: u32,
	num_args: u32,
	i: u32,
	execute_data: *mut zend_execute_data,
	arg: *mut zval,
	expected_type: zend_expected_type,
	error: *mut c_char,
	optional: bool,
}

impl ZendParseParameters {
	#[inline(always)]
	pub unsafe fn start(execute_data: *mut zend_execute_data, min: u32, max: u32) -> Self {
		Self {
			min_num_args: min,
			max_num_args: max,
			num_args: ZEND_NUM_ARGS(execute_data),
			i: 0,
			execute_data,
			arg: null_mut(),
			expected_type: Z_EXPECTED_OK,
			error: null_mut(),
			optional: false,
		}
	}

	#[inline(always)]
	pub unsafe fn check_count(&mut self) -> bool {
		if self.num_args < self.min_num_args || self.num_args > self.max_num_args {
			zend_wrong_parameters_count_error(self.min_num_args, self.max_num_args);
			self.expected_type = Z_EXPECTED_FAILURE;
			return false;
		}
		true
	}

	#[inline(always)]
	pub unsafe fn end(self) -> bool {
		if self.expected_type != Z_EXPECTED_OK {
			zend_wrong_parameter_error(self.i, self.error, self.expected_type, self.arg);
			return false;
		}
		true
	}

	/// Always deref = 0, separate = 0.
	#[inline(always)]
	unsafe fn prologue(&mut self) -> bool {
		self.i += 1;
		ZEND_ASSERT!(self.i <= self.max_num_args);
		ZEND_ASSERT!((self.i > self.min_num_args) == self.optional);
		if self.optional && self.i > self.num_args {
			return false;
		}
		self.arg = ZEND_CALL_ARG(self.execute_data, self.i);
		true
	}

	#[inline(always)]
	fn check(&mut self, parsed: bool, expected_type: zend_expected_type) -> bool {
		if !parsed {
			self.expected_type = expected_type;
		}
		parsed
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_OPTIONAL(&mut self) -> bool {
		self.optional = true;
		true
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_LONG(&mut self, dest: &mut zend_long) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = if Z_TYPE_P(self.arg) == IS_LONG {
			*dest = Z_LVAL_P(self.arg);
			true
		} else {
			zend_parse_arg_long_slow(self.arg, dest, self.i)
		};
		self.check(parsed, Z_EXPECTED_LONG)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_LONG_OR_NULL(&mut self, dest: &mut zend_long, is_null: &mut bool) -> bool {
		if !self.prologue() {
			return false;
		}
		*is_null = false;
		let parsed = if Z_TYPE_P(self.arg) == IS_LONG {
			*dest = Z_LVAL_P(self.arg);
			true
		} else if Z_TYPE_P(self.arg) == IS_NULL {
			*is_null = true;
			*dest = 0;
			true
		} else {
			zend_parse_arg_long_slow(self.arg, dest, self.i)
		};
		self.check(parsed, Z_EXPECTED_LONG_OR_NULL)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_DOUBLE(&mut self, dest: &mut f64) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = if Z_TYPE_P(self.arg) == IS_DOUBLE {
			*dest = Z_DVAL_P(self.arg);
			true
		} else {
			*dest = zend_parse_arg_double_slow(self.arg, self.i);
			!dest.is_nan()
		};
		self.check(parsed, Z_EXPECTED_DOUBLE)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_STR(&mut self, dest: &mut *mut zend_string) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = if Z_TYPE_P(self.arg) == IS_STRING {
			*dest = Z_STR_P(self.arg);
			true
		} else {
			*dest = zend_parse_arg_str_slow(self.arg, self.i);
			!dest.is_null()
		};
		self.check(parsed, Z_EXPECTED_STRING)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_STR_OR_LONG_OR_NULL(
		&mut self,
		dest_str: &mut *mut zend_string,
		dest_long: &mut zend_long,
		is_null: &mut bool,
	) -> bool {
		if !self.prologue() {
			return false;
		}
		*is_null = false;
		let parsed = if Z_TYPE_P(self.arg) == IS_STRING {
			*dest_str = Z_STR_P(self.arg);
			true
		} else if Z_TYPE_P(self.arg) == IS_LONG {
			*dest_str = null_mut();
			*dest_long = Z_LVAL_P(self.arg);
			true
		} else if Z_TYPE_P(self.arg) == IS_NULL {
			*dest_str = null_mut();
			*is_null = true;
			true
		} else {
			zend_parse_arg_str_or_long_slow(self.arg, dest_str, dest_long, self.i)
		};
		self.check(parsed, Z_EXPECTED_STRING_OR_LONG_OR_NULL)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_ARRAY(&mut self, dest: &mut *mut zval) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = Z_TYPE_P(self.arg) == IS_ARRAY;
		if parsed {
			*dest = self.arg;
		}
		self.check(parsed, Z_EXPECTED_ARRAY)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_ARRAY_HT(&mut self, dest: &mut *mut HashTable) -> bool {
		let mut zv = null_mut();
		if !self.Z_PARAM_ARRAY(&mut zv) {
			return false;
		}
		*dest = Z_ARRVAL_P(zv);
		true
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_OBJECT_OF_CLASS_OR_NULL(
		&mut self,
		dest: &mut *mut zval,
		ce: *mut zend_class_entry,
	) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = if Z_TYPE_P(self.arg) == IS_OBJECT
			&& instanceof_function(Z_OBJCE_P(self.arg), ce)
		{
			*dest = self.arg;
			true
		} else if Z_TYPE_P(self.arg) == IS_NULL {
			*dest = null_mut();
			true
		} else {
			self.error = ZSTR_VAL((*ce).name);
			false
		};
		self.check(parsed, Z_EXPECTED_CLASS_OR_NULL)
	}

	#[inline(always)]
	pub unsafe fn Z_PARAM_ENUM(&mut self, dest: &mut c_int, ce: *mut zend_class_entry) -> bool {
		if !self.prologue() {
			return false;
		}
		let parsed = Z_TYPE_P(self.arg) == IS_OBJECT
			&& instanceof_function(Z_OBJCE_P(self.arg), ce);
		if parsed {
			/* zend_enum_fetch_case_id() */
			*dest = (*ZEND_CONTAINER_OF!(Z_OBJ_P(self.arg), zend_enum_obj, std)).case_id;
		} else {
			self.error = ZSTR_VAL((*ce).name);
		}
		self.check(parsed, Z_EXPECTED_CLASS)
	}
}

/// ZEND_PARSE_PARAMETERS_START() to ZEND_PARSE_PARAMETERS_END(). Returns from the calling
/// function on failure.
#[macro_export]
macro_rules! ZEND_PARSE_PARAMETERS {
	($execute_data:ident, $min:expr, $max:expr, {
		$( $z_param:ident($($arg:expr),*); )*
	}) => {
		let mut zpp = $crate::ZendParseParameters::start($execute_data, $min, $max);
		'zpp: {
			if !zpp.check_count() { break 'zpp; }
			$( if !zpp.$z_param($($arg),*) { break 'zpp; } )*
		}
		if !zpp.end() { return; }
	};
}

#[macro_export]
macro_rules! ZEND_PARSE_PARAMETERS_NONE {
	($execute_data:ident) => {
		if $crate::ZEND_NUM_ARGS($execute_data) != 0 {
			$crate::zend_wrong_parameters_none_error();
			return;
		}
	};
}

#[inline(always)]
pub unsafe fn PHP_SHA1Init(context: *mut PHP_SHA1_CTX) {
	PHP_SHA1InitArgs(context, null::<HashTable>().cast_mut());
}
