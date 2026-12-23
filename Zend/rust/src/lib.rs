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

//! Bindings to the Zend Engine for use by the parts of PHP that are written in Rust.
//!
//! Everything that is a real symbol comes from bindgen (`bindings`). Macros and
//! `static inline` functions do not exist as symbols and are ported by hand. They live in a
//! module named after the header they are defined in. Functions keep their name. Macros become
//! a method or a function with a name following the Rust conventions, the documentation
//! mentions the C name: `Z_LVAL_P(zv)` is `(*zv).as_long()`, `ZEND_ASSERT()` is
//! `debug_assert!()`. Constants keep their name.
//!
//! This crate is `no_std` and does not link `alloc`. There is no Rust heap: The only way
//! to allocate is `emalloc!()` and friends, thus `memory_limit` always applies.
//!
//! # `zend_bailout()`
//!
//! Any call into the engine might `longjmp()` across the calling Rust frames, for example
//! when hitting the `memory_limit`. Destructors of values in these frames do not run. Only
//! hold a value that needs `Drop` across a call into the engine if skipping the destructor
//! is harmless. This is the case for memory allocated with `emalloc!()`: It is reclaimed by
//! ZendMM at the end of the request, just like in C.
#![no_std]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

/// Include the bindings that were generated from the bindings.h of an extension as the module
/// `bindings`. They only consist of what is specific to the extension, everything else is taken
/// from this crate.
#[macro_export]
macro_rules! include_bindings {
	($extension:literal) => {
		mod bindings {
			#![allow(clippy::all, dead_code, improper_ctypes, non_camel_case_types, non_upper_case_globals)]
			#![allow(unknown_lints, unnecessary_transmutes)] /* Newer than rust-version. */
			#[allow(unused_imports)]
			use $crate::*;
			include!(concat!(env!("PHP_RUST_BINDINGS"), "/", $extension, ".rs"));
		}
	};
}

mod bindings {
	#![allow(clippy::all, dead_code, improper_ctypes)]
	#![allow(unknown_lints, unnecessary_transmutes)] /* Newer than rust-version. */
	include!(concat!(env!("PHP_RUST_BINDINGS"), "/zend.rs"));
}

mod args;
mod panic;
mod safe;
mod zend_API;
mod zend_alloc;
mod zend_globals_macros;
mod zend_objects_API;
mod zend_portability;
/* zend_string is already taken by the struct. */
#[path = "zend_string.rs"]
mod zend_string_h;
mod zend_types;

pub use args::*;
pub use bindings::*;
pub use safe::*;
pub use zend_API::*;
/* Takes precedence over the static of the same name in the bindings. */
pub use zend_globals_macros::executor_globals;
#[cfg(zts)]
pub use zend_globals_macros::tsrmg_bulk;
pub use zend_objects_API::*;
pub use zend_string_h::*;
