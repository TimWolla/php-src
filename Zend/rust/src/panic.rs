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

use core::fmt::Write;

/// Unbuffered writer to stderr. Must not allocate.
struct Stderr;

impl Write for Stderr {
	fn write_str(&mut self, s: &str) -> core::fmt::Result {
		unsafe { crate::write(2, s.as_ptr().cast(), s.len()) };
		Ok(())
	}
}

/// The precompiled "core" library that is distributed with rustc supports unwinding and
/// references this symbol, which is provided by "std" otherwise. There is no unwinding in PHP,
/// thus it is never called.
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {
	unsafe { crate::abort() }
}

/// A Rust panic is a bug in PHP. Treat it like a failing ZEND_ASSERT() in C: abort() without
/// running any further PHP code. It must not become a zend_bailout(), because the state
/// of the engine is unknown.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
	let _ = writeln!(Stderr, "php: {info}");
	unsafe { crate::abort() }
}
