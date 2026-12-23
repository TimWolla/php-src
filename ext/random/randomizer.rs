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

use crate::gammasection;
use crate::php_random::*;
use crate::random::{range_badscaling, status_alloc, throw_range_attempts_exceeded};
use zend::*;

fn randomizer_common_init(randomizer: &Randomizer, engine_object: ZObj) {
	let (randomizer, engine_object) = (randomizer.as_ptr(), engine_object.as_ptr());

	/* SAFETY: The object implements Random\Engine. It is stored in a readonly property of the
	 * Randomizer, which keeps it alive. */
	unsafe {
		if (*(*engine_object).ce).type_ == ZEND_INTERNAL_CLASS {
			/* Internal classes always php_random_engine struct */
			let engine = php_random_engine_from_obj(engine_object);

			/* Copy engine pointers */
			(*randomizer).engine = (*engine).engine;
		} else {
			/* Self allocation */
			let state: *mut php_random_status_state_user = status_alloc(&raw const php_random_algo_user, false).cast();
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
}

/* {{{ Random\Randomizer::__construct() */
PHP_METHOD! {
	fn zim_Random_Randomizer___construct(this: Randomizer, args: Args) -> () {
		let mut param_engine = None;

		PARSE_ARGS!(args, 0, 1, {
			Z_PARAM_OPTIONAL();
			Z_PARAM_OBJECT_OF_CLASS_OR_NULL(&mut param_engine, EngineClass());
		})?;

		let engine = match param_engine {
			Some(param_engine) => param_engine.to_owned(),
			/* Create default RNG instance */
			None => ZObject::new(SecureClass())?,
		};

		this.std().update_property(RandomizerClass(), c"engine", engine.as_ref())?;

		randomizer_common_init(&this, engine.as_ref());

		Ok(())
	}
}
/* }}} */

/* {{{ Generate a float in [0, 1) */
PHP_METHOD! {
	fn zim_Random_Randomizer_nextFloat(this: Randomizer, args: Args) -> f64 {
		let engine = this.engine();

		let mut result: u64;
		let mut total_size: usize;

		args.none()?;

		result = 0;
		total_size = 0;
		loop {
			let r = engine.generate()?;
			result |= r.result << (total_size * 8);
			total_size += r.size;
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

		Ok(step_size * result as f64)
	}
}
/* }}} */

/* {{{ Generates a random float within a configurable interval.
 *
 * This method uses the γ-section algorithm by Frédéric Goualard.
 */
PHP_METHOD! {
	fn zim_Random_Randomizer_getFloat(this: Randomizer, args: Args) -> f64 {
		let mut min: f64 = 0.0;
		let mut max: f64 = 0.0;
		let mut bounds_type = ZEND_ENUM_Random_IntervalBoundary_ClosedOpen as core::ffi::c_int;

		PARSE_ARGS!(args, 2, 3, {
			Z_PARAM_DOUBLE(&mut min);
			Z_PARAM_DOUBLE(&mut max);
			Z_PARAM_OPTIONAL();
			Z_PARAM_ENUM(&mut bounds_type, IntervalBoundary());
		})?;

		if !min.is_finite() {
			return Err(argument_value_error(1, c"must be finite"));
		}

		if !max.is_finite() {
			return Err(argument_value_error(2, c"must be finite"));
		}

		match bounds_type as zend_enum_Random_IntervalBoundary {
			ZEND_ENUM_Random_IntervalBoundary_ClosedOpen => {
				if max <= min {
					return Err(argument_value_error(2, c"must be greater than argument #1 ($min)"));
				}

				Ok(gammasection::closed_open(this.engine(), min, max))
			}
			ZEND_ENUM_Random_IntervalBoundary_ClosedClosed => {
				if max < min {
					return Err(argument_value_error(2, c"must be greater than or equal to argument #1 ($min)"));
				}

				Ok(gammasection::closed_closed(this.engine(), min, max))
			}
			ZEND_ENUM_Random_IntervalBoundary_OpenClosed => {
				if max <= min {
					return Err(argument_value_error(2, c"must be greater than argument #1 ($min)"));
				}

				Ok(gammasection::open_closed(this.engine(), min, max))
			}
			ZEND_ENUM_Random_IntervalBoundary_OpenOpen => {
				if max <= min {
					return Err(argument_value_error(2, c"must be greater than argument #1 ($min)"));
				}

				let result = gammasection::open_open(this.engine(), min, max);

				if result.is_nan() {
					return Err(value_error(c"The given interval is empty, there are no floats between argument #1 ($min) and argument #2 ($max)"));
				}

				Ok(result)
			}
			_ => unreachable!(),
		}
	}
}
/* }}} */

/* {{{ Generate positive random number */
PHP_METHOD! {
	fn zim_Random_Randomizer_nextInt(this: Randomizer, args: Args) -> zend_long {
		let engine = this.engine();

		args.none()?;

		let result = engine.generate()?;
		if result.size > size_of::<zend_long>() {
			return Err(throw_exception(RandomException(), c"Generated value exceeds size of int", 0));
		}

		Ok((result.result >> 1) as zend_long)
	}
}
/* }}} */

/* {{{ Generate random number in range */
PHP_METHOD! {
	fn zim_Random_Randomizer_getInt(this: Randomizer, args: Args) -> zend_long {
		let engine = this.engine();

		let mut min: zend_long = 0;
		let mut max: zend_long = 0;

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_LONG(&mut min);
			Z_PARAM_LONG(&mut max);
		})?;

		if max < min {
			return Err(argument_value_error(2, c"must be greater than or equal to argument #1 ($min)"));
		}

		match engine.mt19937_mode() {
			Some(mode) if mode != MT_RAND_MT19937 => Ok(range_badscaling(engine.generate()?.result >> 1, min, max)),
			_ => engine.range(min, max),
		}
	}
}
/* }}} */

/* {{{ Generate random bytes string in ordered length */
PHP_METHOD! {
	fn zim_Random_Randomizer_getBytes(this: Randomizer, args: Args) -> ZString {
		let engine = this.engine();

		let mut user_length: zend_long = 0;

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_LONG(&mut user_length);
		})?;

		if user_length < 1 {
			return Err(argument_value_error(1, c"must be greater than 0"));
		}

		let mut retval = ZStringBuilder::new(user_length as usize);

		/* Takes the place of the `goto non_64`. */
		let mut non_64: Option<php_random_result> = None;
		while retval.remaining() >= 8 {
			let result = engine.generate()?;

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

			retval.push(result.result.to_le_bytes());
		}

		while retval.remaining() > 0 {
			let mut result = match non_64.take() {
				Some(result) => result,
				None => engine.generate()?,
			};

			for _ in 0..result.size {
				retval.push([(result.result & 0xff) as u8]);
				result.result >>= 8;
				if retval.remaining() == 0 {
					break;
				}
			}
		}

		Ok(retval.finish())
	}
}
/* }}} */

/* {{{ Shuffling array */
PHP_METHOD! {
	fn zim_Random_Randomizer_shuffleArray(this: Randomizer, args: Args) -> ZArray {
		let mut array = ZArr::default();

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_ARRAY(&mut array);
		})?;

		let mut retval = array.dup();
		this.engine().shuffle_array(&mut retval)?;

		Ok(retval)
	}
}
/* }}} */

/* {{{ Shuffling binary */
PHP_METHOD! {
	fn zim_Random_Randomizer_shuffleBytes(this: Randomizer, args: Args) -> ZString {
		let mut bytes = ZStr::default();

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_STR(&mut bytes);
		})?;

		if bytes.as_bytes().len() < 2 {
			return Ok(bytes.to_owned());
		}

		let mut retval = ZStringBuilder::from_bytes(bytes.as_bytes());
		this.engine().shuffle_bytes(retval.as_bytes_mut())?;

		Ok(retval.finish())
	}
}
/* }}} */

/* {{{ Pick keys */
PHP_METHOD! {
	fn zim_Random_Randomizer_pickArrayKeys(this: Randomizer, args: Args) -> ZVal {
		let mut input = ZArr::default();
		let mut num_req: zend_long = 0;

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_ARRAY(&mut input);
			Z_PARAM_LONG(&mut num_req);
		})?;

		let mut retval = this.engine().pick_array_keys(input, num_req)?;

		/* Keep compatibility, But the result is always an array */
		if !retval.is_array() {
			let mut array = ZArray::new();
			array.as_mut().push(retval);
			retval = array.into();
		}

		Ok(retval)
	}
}
/* }}} */

/* {{{ Get Random Bytes for String */
PHP_METHOD! {
	fn zim_Random_Randomizer_getBytesFromString(this: Randomizer, args: Args) -> ZString {
		let engine = this.engine();

		let mut user_length: zend_long = 0;
		let mut source = ZStr::default();

		PARSE_ARGS!(args, 2, 2, {
			Z_PARAM_STR(&mut source);
			Z_PARAM_LONG(&mut user_length);
		})?;

		let source = source.as_bytes();

		if source.len() < 1 {
			return Err(argument_must_not_be_empty_error(1));
		}

		/* C calculates this before the check above, relying on the wrap around of size_t. */
		let max_offset = source.len() - 1;

		if user_length < 1 {
			return Err(argument_value_error(2, c"must be greater than 0"));
		}

		let mut retval = ZStringBuilder::new(user_length as usize);

		if max_offset > 0xff {
			while retval.remaining() > 0 {
				let offset = engine.range(0, max_offset as zend_long)?;

				retval.push([source[offset as usize]]);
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
			while retval.remaining() > 0 {
				let result = engine.generate()?;

				let mut offsets = result.result & mask;
				for _ in 0..result.size {
					let offset = (offsets & 0xff) as usize;
					offsets >>= 8;

					if offset > max_offset {
						failures += 1;
						if failures > PHP_RANDOM_RANGE_ATTEMPTS {
							return Err(throw_range_attempts_exceeded());
						}

						continue;
					}

					failures = 0;

					retval.push([source[offset]]);
					if retval.remaining() == 0 {
						break;
					}
				}
			}
		}

		Ok(retval.finish())
	}
}
/* }}} */

/* {{{ Random\Randomizer::__serialize() */
PHP_METHOD! {
	fn zim_Random_Randomizer___serialize(this: Randomizer, args: Args) -> ZArray {
		args.none()?;

		let mut retval = ZArray::new();
		retval.as_mut().push(this.std().dup_properties());

		Ok(retval)
	}
}
/* }}} */

/* {{{ Random\Randomizer::__unserialize() */
PHP_METHOD! {
	fn zim_Random_Randomizer___unserialize(this: Randomizer, args: Args) -> () {
		let mut d = ZArr::default();

		PARSE_ARGS!(args, 1, 1, {
			Z_PARAM_ARRAY(&mut d);
		})?;

		let invalid_data = || throw_exception(ClassEntry::Exception(), c"Invalid serialization data for Random\\Randomizer object", 0);

		/* Verify the expected number of elements, this implicitly ensures that no additional elements are present. */
		if d.len() != 1 {
			return Err(invalid_data());
		}

		let Some(members) = d.get_array(0) else {
			return Err(invalid_data());
		};
		if this.std().load_properties(members).is_err() {
			return Err(invalid_data());
		}

		/* C does not perform this check and crashes if the engine is missing. */
		let Some(engine) = this.std().read_property_object(RandomizerClass(), c"engine") else {
			return Err(invalid_data());
		};
		randomizer_common_init(&this, engine.as_ref());

		Ok(())
	}
}
/* }}} */
