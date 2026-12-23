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
   +----------------------------------------------------------------------+
*/

use crate::php_random::*;
use core::ptr::{fn_addr_eq, null_mut};
use zend::*;

unsafe fn randomizer_common_init(randomizer: *mut php_random_randomizer, engine_object: *mut zend_object) {
	if (*(*engine_object).ce).type_ == ZEND_INTERNAL_CLASS {
		/* Internal classes always php_random_engine struct */
		let engine = php_random_engine_from_obj(engine_object);

		/* Copy engine pointers */
		(*randomizer).engine = (*engine).engine;
	} else {
		/* Self allocation */
		let state: *mut php_random_status_state_user = php_random_status_alloc(&raw const php_random_algo_user, false).cast();
		(*randomizer).engine = php_random_algo_with_state {
			algo: &raw const php_random_algo_user,
			state: state.cast(),
		};

		/* Create compatible state */
		(*state).object = engine_object;
		(*state).generate_method = zend_hash_str_find_ptr(&raw const (*(*engine_object).ce).function_table, c"generate".as_ptr(), c"generate".count_bytes()).cast();

		/* Mark self-allocated for memory management */
		(*randomizer).is_userland_algo = true;
	}
}

/* {{{ Random\Randomizer::__construct() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer___construct(execute_data: *mut zend_execute_data, _return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut engine = zval_uninit();
	let mut param_engine: *mut zval = null_mut();

	ZEND_PARSE_PARAMETERS!(execute_data, 0, 1, {
		Z_PARAM_OPTIONAL();
		Z_PARAM_OBJECT_OF_CLASS_OR_NULL(&mut param_engine, random_ce_Random_Engine);
	});

	if !param_engine.is_null() {
		ZVAL_COPY(&mut engine, param_engine);
	} else {
		/* Create default RNG instance */
		object_init_ex(&mut engine, random_ce_Random_Engine_Secure);
	}

	zend_update_property(random_ce_Random_Randomizer, Z_OBJ_P(ZEND_THIS(execute_data)), c"engine".as_ptr(), c"engine".count_bytes(), &mut engine);

	OBJ_RELEASE(Z_OBJ_P(&engine));

	if !EG!(exception).is_null() {
		RETURN_THROWS!();
	}

	randomizer_common_init(randomizer, Z_OBJ_P(&engine));
}
/* }}} */

/* {{{ Generate a float in [0, 1) */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_nextFloat(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let engine = (*randomizer).engine;

	let mut result: u64;
	let mut total_size: usize;

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	result = 0;
	total_size = 0;
	loop {
		let r = algo_generate(engine);
		result |= r.result << (total_size * 8);
		total_size += r.size;
		if !EG!(exception).is_null() {
			RETURN_THROWS!();
		}
		if total_size >= size_of::<u64>() {
			break;
		}
	}

	/* A double has 53 bits of precision, thus we must not
	 * use the full 64 bits of the uint64_t, because we would
	 * introduce a bias / rounding error.
	 */
	const _: () = assert!(f64::MANTISSA_DIGITS == 53);
	const step_size: f64 = 1.0 / (1u64 << 53) as f64;

	/* Use the upper 53 bits, because some engine's lower bits
	 * are of lower quality.
	 */
	result >>= 11;

	RETURN_DOUBLE!(return_value, step_size * result as f64);
}
/* }}} */

/* {{{ Generates a random float within a configurable interval.
 *
 * This method uses the γ-section algorithm by Frédéric Goualard.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_getFloat(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut min: f64 = 0.0;
	let mut max: f64 = 0.0;
	let mut bounds_type = ZEND_ENUM_Random_IntervalBoundary_ClosedOpen as core::ffi::c_int;

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 3, {
		Z_PARAM_DOUBLE(&mut min);
		Z_PARAM_DOUBLE(&mut max);
		Z_PARAM_OPTIONAL();
		Z_PARAM_ENUM(&mut bounds_type, random_ce_Random_IntervalBoundary);
	});

	if !min.is_finite() {
		zend_argument_value_error(1, c"must be finite".as_ptr());
		RETURN_THROWS!();
	}

	if !max.is_finite() {
		zend_argument_value_error(2, c"must be finite".as_ptr());
		RETURN_THROWS!();
	}

	match bounds_type as zend_enum_Random_IntervalBoundary {
		ZEND_ENUM_Random_IntervalBoundary_ClosedOpen => {
			if max <= min {
				zend_argument_value_error(2, c"must be greater than argument #1 ($min)".as_ptr());
				RETURN_THROWS!();
			}

			RETURN_DOUBLE!(return_value, php_random_gammasection_closed_open((*randomizer).engine, min, max));
		}
		ZEND_ENUM_Random_IntervalBoundary_ClosedClosed => {
			if max < min {
				zend_argument_value_error(2, c"must be greater than or equal to argument #1 ($min)".as_ptr());
				RETURN_THROWS!();
			}

			RETURN_DOUBLE!(return_value, php_random_gammasection_closed_closed((*randomizer).engine, min, max));
		}
		ZEND_ENUM_Random_IntervalBoundary_OpenClosed => {
			if max <= min {
				zend_argument_value_error(2, c"must be greater than argument #1 ($min)".as_ptr());
				RETURN_THROWS!();
			}

			RETURN_DOUBLE!(return_value, php_random_gammasection_open_closed((*randomizer).engine, min, max));
		}
		ZEND_ENUM_Random_IntervalBoundary_OpenOpen => {
			if max <= min {
				zend_argument_value_error(2, c"must be greater than argument #1 ($min)".as_ptr());
				RETURN_THROWS!();
			}

			ZVAL_DOUBLE(return_value, php_random_gammasection_open_open((*randomizer).engine, min, max));

			if Z_DVAL_P(return_value).is_nan() {
				zend_value_error(c"The given interval is empty, there are no floats between argument #1 ($min) and argument #2 ($max)".as_ptr());
				RETURN_THROWS!();
			}
		}
		_ => {}
	}
}
/* }}} */

/* {{{ Generate positive random number */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_nextInt(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let engine = (*randomizer).engine;

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	let result = algo_generate(engine);
	if !EG!(exception).is_null() {
		RETURN_THROWS!();
	}
	if result.size > size_of::<zend_long>() {
		zend_throw_exception(random_ce_Random_RandomException, c"Generated value exceeds size of int".as_ptr(), 0);
		RETURN_THROWS!();
	}

	RETURN_LONG!(return_value, (result.result >> 1) as zend_long);
}
/* }}} */

/* {{{ Generate random number in range */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_getInt(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let engine = (*randomizer).engine;

	let result: zend_long;
	let mut min: zend_long = 0;
	let mut max: zend_long = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_LONG(&mut min);
		Z_PARAM_LONG(&mut max);
	});

	if max < min {
		zend_argument_value_error(2, c"must be greater than or equal to argument #1 ($min)".as_ptr());
		RETURN_THROWS!();
	}

	if fn_addr_eq((*engine.algo).range.unwrap_unchecked(), php_random_algo_mt19937.range.unwrap_unchecked())
		&& (*engine.state.cast::<php_random_status_state_mt19937>()).mode != MT_RAND_MT19937
	{
		let r = algo_generate(engine).result >> 1;

		/* This is an inlined version of the RAND_RANGE_BADSCALING macro that does not invoke UB when encountering
		 * (max - min) > ZEND_LONG_MAX.
		 */
		let offset = ((max as f64 - min as f64 + 1.0) * (r as f64 / (PHP_MT_RAND_MAX as f64 + 1.0))) as zend_ulong;

		result = offset.wrapping_add(min as zend_ulong) as zend_long;
	} else {
		result = algo_range(engine, min, max);
	}

	if !EG!(exception).is_null() {
		RETURN_THROWS!();
	}

	RETURN_LONG!(return_value, result);
}
/* }}} */

/* {{{ Generate random bytes string in ordered length */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_getBytes(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let engine = (*randomizer).engine;

	let mut user_length: zend_long = 0;
	let mut total_size: usize = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_LONG(&mut user_length);
	});

	if user_length < 1 {
		zend_argument_value_error(1, c"must be greater than 0".as_ptr());
		RETURN_THROWS!();
	}

	let length = user_length as usize;
	let retval = zend_string_alloc(length, false);

	/* Takes the place of the `goto non_64`. */
	let mut non_64: Option<php_random_result> = None;
	while total_size + 8 <= length {
		let result = algo_generate(engine);
		if !EG!(exception).is_null() {
			zend_string_efree(retval);
			RETURN_THROWS!();
		}

		/* If the result is not 64 bits, we can't use the fast path and
		 * we don't attempt to use it in the future, because we don't
		 * expect engines to change their output size.
		 *
		 * While it would be possible to always memcpy() the entire output,
		 * using result.size as the length that would result in much worse
		 * assembly, because it will actually emit a call to memcpy()
		 * instead of just storing the 64 bit value at a memory offset.
		 */
		if result.size != 8 {
			non_64 = Some(result);
			break;
		}

		ZSTR_VAL(retval).add(total_size).cast::<[u8; 8]>().write(result.result.to_le_bytes());
		total_size += 8;
	}

	while total_size < length {
		let mut result = match non_64.take() {
			Some(result) => result,
			None => {
				let result = algo_generate(engine);
				if !EG!(exception).is_null() {
					zend_string_efree(retval);
					RETURN_THROWS!();
				}
				result
			}
		};

		for _ in 0..result.size {
			*ZSTR_VAL(retval).add(total_size) = (result.result & 0xff) as _;
			total_size += 1;
			result.result >>= 8;
			if total_size >= length {
				break;
			}
		}
	}

	*ZSTR_VAL(retval).add(length) = 0;
	RETURN_NEW_STR!(return_value, retval);
}
/* }}} */

/* {{{ Shuffling array */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_shuffleArray(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut array: *mut zval = null_mut();

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_ARRAY(&mut array);
	});

	ZVAL_ARR(return_value, zend_array_dup(Z_ARRVAL_P(array)));
	if !php_array_data_shuffle((*randomizer).engine, return_value) {
		RETURN_THROWS!();
	}
}
/* }}} */

/* {{{ Shuffling binary */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_shuffleBytes(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut bytes: *mut zend_string = null_mut();

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_STR(&mut bytes);
	});

	if ZSTR_LEN(bytes) < 2 {
		RETURN_STR_COPY!(return_value, bytes);
	}

	ZVAL_STRINGL(return_value, ZSTR_VAL(bytes), ZSTR_LEN(bytes));
	if !php_binary_string_shuffle((*randomizer).engine, Z_STRVAL_P(return_value), Z_STRLEN_P(return_value) as zend_long) {
		RETURN_THROWS!();
	}
}
/* }}} */

/* {{{ Pick keys */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_pickArrayKeys(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut input: *mut zval = null_mut();
	let mut t = zval_uninit();
	let mut num_req: zend_long = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_ARRAY(&mut input);
		Z_PARAM_LONG(&mut num_req);
	});

	if !php_array_pick_keys((*randomizer).engine, input, num_req, return_value, false) {
		RETURN_THROWS!();
	}

	/* Keep compatibility, But the result is always an array */
	if Z_TYPE_P(return_value) != IS_ARRAY {
		ZVAL_COPY_VALUE(&mut t, return_value);
		array_init(return_value);
		zend_hash_next_index_insert(Z_ARRVAL_P(return_value), &mut t);
	}
}
/* }}} */

/* {{{ Get Random Bytes for String */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer_getBytesFromString(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let engine = (*randomizer).engine;

	let mut user_length: zend_long = 0;
	let mut source: *mut zend_string = null_mut();
	let mut total_size: usize = 0;

	ZEND_PARSE_PARAMETERS!(execute_data, 2, 2, {
		Z_PARAM_STR(&mut source);
		Z_PARAM_LONG(&mut user_length);
	});

	let source_length = ZSTR_LEN(source);

	if source_length < 1 {
		zend_argument_must_not_be_empty_error(1);
		RETURN_THROWS!();
	}

	/* C calculates this before the check above, relying on the wrap around of size_t. */
	let max_offset = source_length - 1;

	if user_length < 1 {
		zend_argument_value_error(2, c"must be greater than 0".as_ptr());
		RETURN_THROWS!();
	}

	let length = user_length as usize;
	let retval = zend_string_alloc(length, false);

	if max_offset > 0xff {
		while total_size < length {
			let offset = algo_range(engine, 0, max_offset as zend_long) as u64;

			if !EG!(exception).is_null() {
				zend_string_efree(retval);
				RETURN_THROWS!();
			}

			*ZSTR_VAL(retval).add(total_size) = *ZSTR_VAL(source).add(offset as usize);
			total_size += 1;
		}
	} else {
		let mut mask = max_offset as u64;
		// Copy the top-most bit into all lower bits.
		// Shifting by 4 is sufficient, because max_offset
		// is guaranteed to fit in an 8-bit integer at this
		// point.
		mask |= mask >> 1;
		mask |= mask >> 2;
		mask |= mask >> 4;
		// Expand the lowest byte into all bytes.
		mask *= 0x0101010101010101;

		let mut failures: u32 = 0;
		while total_size < length {
			let result = algo_generate(engine);
			if !EG!(exception).is_null() {
				zend_string_efree(retval);
				RETURN_THROWS!();
			}

			let mut offsets = result.result & mask;
			for _ in 0..result.size {
				let offset = offsets & 0xff;
				offsets >>= 8;

				if offset > max_offset as u64 {
					failures += 1;
					if failures > PHP_RANDOM_RANGE_ATTEMPTS {
						zend_string_efree(retval);
						zend_throw_error(random_ce_Random_BrokenRandomEngineError, c"Failed to generate an acceptable random number in %d attempts".as_ptr(), PHP_RANDOM_RANGE_ATTEMPTS);
						RETURN_THROWS!();
					}

					continue;
				}

				failures = 0;

				*ZSTR_VAL(retval).add(total_size) = *ZSTR_VAL(source).add(offset as usize);
				total_size += 1;
				if total_size >= length {
					break;
				}
			}
		}
	}

	*ZSTR_VAL(retval).add(length) = 0;
	RETURN_NEW_STR!(return_value, retval);
}
/* }}} */

/* {{{ Random\Randomizer::__serialize() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer___serialize(execute_data: *mut zend_execute_data, return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut t = zval_uninit();

	ZEND_PARSE_PARAMETERS_NONE!(execute_data);

	array_init(return_value);
	ZVAL_ARR(&mut t, zend_array_dup(zend_std_get_properties(&raw mut (*randomizer).std)));
	zend_hash_next_index_insert(Z_ARRVAL_P(return_value), &mut t);
}
/* }}} */

/* {{{ Random\Randomizer::__unserialize() */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zim_Random_Randomizer___unserialize(execute_data: *mut zend_execute_data, _return_value: *mut zval) {
	let randomizer = Z_RANDOM_RANDOMIZER_P(ZEND_THIS(execute_data));
	let mut d: *mut HashTable = null_mut();

	ZEND_PARSE_PARAMETERS!(execute_data, 1, 1, {
		Z_PARAM_ARRAY_HT(&mut d);
	});

	/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
	if zend_hash_num_elements(d) != 1 {
		zend_throw_exception(null_mut(), c"Invalid serialization data for Random\\Randomizer object".as_ptr(), 0);
		RETURN_THROWS!();
	}

	let members_zv = zend_hash_index_find(d, 0);
	if members_zv.is_null() || Z_TYPE_P(members_zv) != IS_ARRAY {
		zend_throw_exception(null_mut(), c"Invalid serialization data for Random\\Randomizer object".as_ptr(), 0);
		RETURN_THROWS!();
	}
	object_properties_load(&raw mut (*randomizer).std, Z_ARRVAL_P(members_zv));
	if !EG!(exception).is_null() {
		zend_throw_exception(null_mut(), c"Invalid serialization data for Random\\Randomizer object".as_ptr(), 0);
		RETURN_THROWS!();
	}

	let zengine = zend_read_property((*randomizer).std.ce, &raw mut (*randomizer).std, c"engine".as_ptr(), c"engine".count_bytes(), /* silent */ true, null_mut());
	randomizer_common_init(randomizer, Z_OBJ_P(zengine));
}
/* }}} */
