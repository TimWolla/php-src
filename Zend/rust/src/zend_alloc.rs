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

//! Macros instead of functions, because they pass the location of the caller to ZendMM in
//! debug builds. Leaks in Rust code are reported with the file and line of the Rust code.

#[doc(hidden)]
#[macro_export]
macro_rules! zend_mm_call {
	($function:ident($($arg:expr),*)) => {{
		#[cfg(zend_debug)]
		let ret = $crate::$function(
			$($arg,)*
			concat!(file!(), "\0").as_ptr().cast(), line!(),
			::core::ptr::null(), 0,
		);
		#[cfg(not(zend_debug))]
		let ret = $crate::$function($($arg),*);
		ret
	}};
}

#[macro_export]
macro_rules! emalloc {
	($size:expr) => { $crate::zend_mm_call!(_emalloc($size)) };
}

#[macro_export]
macro_rules! safe_emalloc {
	($nmemb:expr, $size:expr, $offset:expr) => {
		$crate::zend_mm_call!(_safe_emalloc($nmemb, $size, $offset))
	};
}

#[macro_export]
macro_rules! efree {
	($ptr:expr) => { $crate::zend_mm_call!(_efree(($ptr).cast())) };
}

#[macro_export]
macro_rules! pecalloc {
	($nmemb:expr, $size:expr, $persistent:expr) => {
		if $persistent {
			$crate::zend_mm_call!(__zend_calloc($nmemb, $size))
		} else {
			$crate::zend_mm_call!(_ecalloc($nmemb, $size))
		}
	};
}

#[macro_export]
macro_rules! pefree {
	($ptr:expr, $persistent:expr) => {
		if $persistent {
			$crate::free(($ptr).cast());
		} else {
			$crate::efree!($ptr);
		}
	};
}
