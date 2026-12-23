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
   | Author: Hartmut Holzgraefe <hholzgra@php.net>                        |
   +----------------------------------------------------------------------+
 */

//! ext/ctype/ in Rust.
#![no_std]
#![allow(non_upper_case_globals)]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]

use bindings::*;
use core::ffi::c_int;
use core::ptr::null;
use zend::*;

zend::include_bindings!("ctype");

/// One of the character classes of <ctype.h>, for example isalnum(). Which characters are part
/// of it depends on the locale.
#[derive(Clone, Copy)]
struct Class {
	/// The bit used by the macro version of the function.
	#[cfg(target_env = "gnu")]
	bit: u32,
	#[cfg(not(target_env = "gnu"))]
	function: unsafe extern "C" fn(c_int) -> c_int,
}

macro_rules! class {
	($function:ident, $bit:ident) => {
		Class {
			#[cfg(target_env = "gnu")]
			bit: $bit,
			#[cfg(not(target_env = "gnu"))]
			function: $function,
		}
	};
}

impl Class {
	/// The macros of glibc read from a table, which heavily reduces the overhead compared to
	/// calling the function for every character. (GH-11997)
	#[cfg(target_env = "gnu")]
	#[inline]
	fn contains_all(self, characters: &[u8]) -> bool {
		/* SAFETY: The table is valid for -128..=255 until the locale is changed. */
		let table = unsafe { *__ctype_b_loc() };
		characters.iter().all(|&c| u32::from(unsafe { *table.add(c.into()) }) & self.bit != 0)
	}

	#[cfg(not(target_env = "gnu"))]
	#[inline]
	fn contains_all(self, characters: &[u8]) -> bool {
		characters.iter().all(|&c| unsafe { (self.function)(c.into()) } != 0)
	}
}

#[inline]
fn check(args: Args, class: Class, allow_digits: bool, allow_minus: bool) -> ZResult<bool> {
	let mut args = args.parse(1..=1)?;
	let c: &zval = args.required()?;

	if let Some(string) = c.as_zstr() {
		let string = string.as_bytes();
		return Ok(!string.is_empty() && class.contains_all(string));
	}

	Ok(check_fallback(c, class, allow_digits, allow_minus))
}

/// Slow fallback for deprecated cases defined in a no-inline function to not bloat code.
#[cold]
#[inline(never)]
fn check_fallback(c: &zval, class: Class, allow_digits: bool, allow_minus: bool) -> bool {
	unsafe {
		php_error_docref(
			null(),
			E_DEPRECATED as c_int,
			c"Argument of type %s will be interpreted as string in the future".as_ptr(),
			zend_zval_type_name(c),
		);
	}

	match c.as_long() {
		Some(l @ 0..=255) => class.contains_all(&[l as u8]),
		Some(l @ -128..=-1) => class.contains_all(&[(l + 256) as u8]),
		Some(256..) => allow_digits,
		Some(_) => allow_minus,
		None => false,
	}
}

php_function! {
	/// Checks for alphanumeric character(s)
	fn zif_ctype_alnum(args: Args) -> bool {
		check(args, class!(isalnum, _ISalnum), true, false)
	}
}

php_function! {
	/// Checks for alphabetic character(s)
	fn zif_ctype_alpha(args: Args) -> bool {
		check(args, class!(isalpha, _ISalpha), false, false)
	}
}

php_function! {
	/// Checks for control character(s)
	fn zif_ctype_cntrl(args: Args) -> bool {
		check(args, class!(iscntrl, _IScntrl), false, false)
	}
}

php_function! {
	/// Checks for numeric character(s)
	fn zif_ctype_digit(args: Args) -> bool {
		check(args, class!(isdigit, _ISdigit), true, false)
	}
}

php_function! {
	/// Checks for lowercase character(s)
	fn zif_ctype_lower(args: Args) -> bool {
		check(args, class!(islower, _ISlower), false, false)
	}
}

php_function! {
	/// Checks for any printable character(s) except space
	fn zif_ctype_graph(args: Args) -> bool {
		check(args, class!(isgraph, _ISgraph), true, true)
	}
}

php_function! {
	/// Checks for printable character(s)
	fn zif_ctype_print(args: Args) -> bool {
		check(args, class!(isprint, _ISprint), true, true)
	}
}

php_function! {
	/// Checks for any printable character which is not whitespace or an alphanumeric character
	fn zif_ctype_punct(args: Args) -> bool {
		check(args, class!(ispunct, _ISpunct), false, false)
	}
}

php_function! {
	/// Checks for whitespace character(s)
	fn zif_ctype_space(args: Args) -> bool {
		check(args, class!(isspace, _ISspace), false, false)
	}
}

php_function! {
	/// Checks for uppercase character(s)
	fn zif_ctype_upper(args: Args) -> bool {
		check(args, class!(isupper, _ISupper), false, false)
	}
}

php_function! {
	/// Checks for character(s) representing a hexadecimal digit
	fn zif_ctype_xdigit(args: Args) -> bool {
		check(args, class!(isxdigit, _ISxdigit), true, false)
	}
}

/// PHP_MINFO_FUNCTION(ctype)
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zm_info_ctype(_zend_module: *mut zend_module_entry) {
	unsafe {
		php_info_print_table_start();
		php_info_print_table_row(2, c"ctype functions".as_ptr(), c"enabled".as_ptr());
		php_info_print_table_end();
	}
}
