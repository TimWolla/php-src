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

//! The part of ext/zend_test/ that tests the integration of Rust itself. It does not exist in
//! builds without --enable-rust.
//!
//! These functions verify that memory allocated by Rust types is managed by ZendMM, unless they
//! are explicitly persistent.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use bindings::*;
use zend::*;

zend::include_bindings!("zend_test");

/// ZT_G(): `(*globals()).rust_strings`
#[cfg(not(zts))]
fn globals() -> *mut zend_zend_test_globals {
	&raw mut zend_test_globals
}

/// ZT_G(): `(*globals()).rust_strings`
#[cfg(zts)]
fn globals() -> *mut zend_zend_test_globals {
	unsafe { tsrmg_bulk(zend_test_globals_id).cast() }
}

fn memory_usage() -> usize {
	unsafe { zend_memory_usage(false) }
}

/// Create a Vec with the given number of elements, one after the other to have it grow many
/// times. Returns by how much this increased memory_get_usage().
fn fill_vec<T: PartialEq>(
	php: Php,
	elements: zend_long,
	fallible: bool,
	element: impl Fn(zend_long) -> T,
) -> ZResult<zend_long> {
	let before = memory_usage();
	let mut vec = Vec::new();

	for i in 0..elements {
		if fallible {
			vec.reserve_or_throw(php, 1)?;
		}
		vec.push(element(i));
	}
	let used = memory_usage() - before;

	assert!(vec.as_ptr().is_aligned());
	assert!((0..elements).zip(&vec).all(|(i, value)| *value == element(i)));

	Ok(used as zend_long)
}

/// A type with an alignment that is not supported by emalloc().
#[derive(PartialEq)]
#[repr(align(64))]
struct Overaligned(zend_long);

php_function! {
	fn zend_test_rust_vec(php: Php, args: Args) -> zend_long {
		let mut args = args.parse(1..=1)?;
		let elements: zend_long = args.required()?;

		fill_vec(php, elements, false, |i| i)
	}
}

php_function! {
	/// The same, but stop when hitting the memory_limit.
	fn zend_test_rust_vec_fallible(php: Php, args: Args) -> zend_long {
		let mut args = args.parse(1..=1)?;
		let elements: zend_long = args.required()?;

		fill_vec(php, elements, true, |i| i)
	}
}

php_function! {
	fn zend_test_rust_vec_overaligned(php: Php, args: Args) -> zend_long {
		let mut args = args.parse(1..=1)?;
		let elements: zend_long = args.required()?;

		fill_vec(php, elements, false, Overaligned)
	}
}

php_function! {
	fn zend_test_rust_vec_overaligned_fallible(php: Php, args: Args) -> zend_long {
		let mut args = args.parse(1..=1)?;
		let elements: zend_long = args.required()?;

		fill_vec(php, elements, true, Overaligned)
	}
}

php_function! {
	/// implode(',', range(0, $elements - 1)) with a separate String for each of the numbers.
	fn zend_test_rust_string(php: Php, args: Args) -> ZString {
		let mut args = args.parse(1..=1)?;
		let elements: zend_long = args.required()?;

		let mut numbers: Vec<String> = Vec::new();
		numbers.reserve_or_throw(php, elements.try_into().unwrap_or(0))?;
		numbers.extend((0..elements).map(|i| i.to_string()));
		let result: String = numbers.join(",");

		Ok(ZString::from_bytes(php, result.as_bytes()))
	}
}

/// The type of ZT_G(rust_strings).
type PersistentStrings = persistent::Vec<persistent::String>;

php_function! {
	/// Store the value and return everything that was stored since the start of the process
	/// (thread for ZTS), including by previous requests.
	fn zend_test_rust_persistent(php: Php, args: Args) -> ZArray {
		let mut args = args.parse(1..=1)?;
		let value: ZStr = args.required()?;

		let Ok(value) = core::str::from_utf8(value.as_bytes()) else {
			return Err(argument_value_error(php, 1, c"must be valid UTF-8"));
		};

		/* SAFETY: It is only accessed by this file and nothing below calls into userland. */
		let strings = unsafe {
			let strings = &raw mut (*globals()).rust_strings;
			if (*strings).is_null() {
				*strings = persistent::Box::into_raw(persistent::Box::new(PersistentStrings::new())).cast();
			}
			&mut *(*strings).cast::<PersistentStrings>()
		};
		strings.push(value.into());

		let mut result = ZArray::new(php);
		for string in strings.iter() {
			result.as_mut().push(ZString::from_bytes(php, string.as_bytes()));
		}
		Ok(result)
	}
}

/// Called by PHP_GSHUTDOWN_FUNCTION(zend_test)
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zend_test_rust_gshutdown(globals: *mut zend_zend_test_globals) {
	unsafe {
		let strings = (*globals).rust_strings.cast::<PersistentStrings>();
		if !strings.is_null() {
			drop(persistent::Box::from_raw(strings));
		}
	}
}
