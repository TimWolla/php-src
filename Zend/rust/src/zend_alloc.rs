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

use crate::heap::{allocate, reallocate};
use crate::*;
use ::alloc::string::String;
use ::alloc::vec::Vec;
use core::alloc::Layout;
use core::mem::ManuallyDrop;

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

/// Returns null if the memory_limit would be exceeded.
#[macro_export]
macro_rules! femalloc {
	($size:expr) => { $crate::zend_mm_call!(_femalloc($size)) };
}

#[macro_export]
macro_rules! erealloc {
	($ptr:expr, $size:expr) => { $crate::zend_mm_call!(_erealloc(($ptr).cast(), $size)) };
}

/// Returns null if the memory_limit would be exceeded.
#[macro_export]
macro_rules! ferealloc {
	($ptr:expr, $size:expr) => { $crate::zend_mm_call!(_ferealloc(($ptr).cast(), $size)) };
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

/// The equivalent of femalloc() and ferealloc(): Exceeding the memory_limit is an error that is
/// returned to the caller, which can release everything and stop. Use this for every allocation
/// with a size that depends on the user. The try_reserve() of Vec and String is not suitable,
/// because an allocator cannot tell it apart from the functions that may not fail.
pub trait ReserveOrThrow {
	/// Same as reserve(). The size is checked as well. The fatal error is reported already if
	/// this fails.
	fn reserve_or_throw(&mut self, php: Php, additional: usize) -> ZResult<()>;
}

impl<T> ReserveOrThrow for Vec<T> {
	#[inline]
	fn reserve_or_throw(&mut self, php: Php, additional: usize) -> ZResult<()> {
		/* This always is the case for types without a size. */
		if self.capacity() - self.len() >= additional {
			return Ok(());
		}
		grow_or_throw(self, php, additional)
	}
}

fn grow_or_throw<T>(vec: &mut Vec<T>, php: Php, additional: usize) -> ZResult<()> {
	let capacity = vec.len().saturating_add(additional).max(vec.capacity().saturating_mul(2)).max(4);

	let ptr = match Layout::array::<T>(capacity) {
		Ok(layout) => unsafe {
			if vec.capacity() == 0 {
				allocate(layout, true)
			} else {
				let old = Layout::array::<T>(vec.capacity()).unwrap_unchecked();
				reallocate(vec.as_mut_ptr().cast(), old, layout.size(), true)
			}
		},
		/* Reports the overflow. */
		Err(_) => unsafe { zend_mm_call!(_safe_femalloc(capacity, size_of::<T>(), 0)).cast() },
	};
	if ptr.is_null() {
		return Err(out_of_memory(php));
	}

	/* SAFETY: Same as what the Vec would have received from the global allocator, the previous
	 * memory already is released. */
	unsafe {
		let old = ManuallyDrop::new(core::mem::take(vec));
		*vec = Vec::from_raw_parts(ptr.cast(), old.len(), capacity);
	}
	Ok(())
}

impl ReserveOrThrow for String {
	fn reserve_or_throw(&mut self, php: Php, additional: usize) -> ZResult<()> {
		/* SAFETY: This does not modify the contents. */
		unsafe { self.as_mut_vec() }.reserve_or_throw(php, additional)
	}
}

/// To be used after a fallible allocation returned null: Report the fatal error.
#[cold]
fn out_of_memory(php: Php) -> Thrown {
	unsafe { zend_handle_delayed_oom() };
	Thrown::new(php)
}
