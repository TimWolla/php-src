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

/// Checked in debug builds only. Unlike in C the condition is *not* turned into an
/// optimizer hint in release builds, but it is always type checked.
#[macro_export]
macro_rules! ZEND_ASSERT {
	($cond:expr) => {
		if cfg!(zend_debug) {
			assert!($cond);
		}
	};
}

/// Obtain a pointer to the struct a member is embedded in.
#[macro_export]
macro_rules! ZEND_CONTAINER_OF {
	($ptr:expr, $type:ty, $member:ident) => {
		($ptr)
			.byte_sub(::core::mem::offset_of!($type, $member))
			.cast::<$type>()
	};
}

/// Statically verify that the Rust definitions of the given functions match what the C
/// headers promise to everyone else. This replaces C's check of a definition against the
/// preceding declaration: The elements of an array need to have a common function pointer
/// type, thus any difference in signature is a compile error.
#[macro_export]
macro_rules! assert_matches_header {
	($($function:ident),* $(,)?) => {
		const _: () = { $( let _ = [$crate::$function, self::$function]; )* };
	};
}
