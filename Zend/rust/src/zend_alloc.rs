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

use crate::*;
use ::alloc::string::String;
use ::alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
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

/// Has the types of the "alloc" crate, for example Vec and String, allocate with ZendMM, thus
/// `memory_limit` applies to them in the same way as it does to emalloc(): Exceeding the
/// limit succeeds, but results in a fatal error once the current function returns. Exceeding the
/// hard limit immediately terminates the process. As a Vec grows by doubling its capacity, the
/// former quickly turns into the latter. Use ReserveOrThrow if the size is not known to be small.
/// A size that exceeds the address space is a panic ("capacity overflow") otherwise.
///
/// This is the per-request heap: Nothing that is allocated may outlive the request, for example
/// by storing it in a static or in the module globals. Use the types in `persistent` for that.
///
/// If there is a leak, then the report of a debug build mentions this file instead of the code that
/// leaked the memory, because an allocator does not know the location of its caller.
struct ZendMM;

#[global_allocator]
static GLOBAL: ZendMM = ZendMM;

/* SAFETY: Without `fallible` these either return a valid pointer or do not return at all. */
unsafe impl GlobalAlloc for ZendMM {
	#[inline]
	unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
		allocate(layout, false)
	}

	#[inline]
	unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
		if layout.align() <= MIN_ALIGN {
			efree!(ptr);
		} else {
			efree!(ptr.cast::<*mut u8>().sub(1).read());
		}
	}

	#[inline]
	unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
		reallocate(ptr, layout, new_size, false)
	}
}

/// The alignment that is guaranteed by emalloc().
const MIN_ALIGN: usize = PHP_RUST_ZEND_MM_ALIGNMENT as usize;

/// Returns null if `fallible` is set and the memory_limit would be exceeded.
#[inline]
unsafe fn allocate(layout: Layout, fallible: bool) -> *mut u8 {
	let allocate = |size: usize| -> *mut u8 {
		if fallible { femalloc!(size).cast() } else { emalloc!(size).cast() }
	};

	if layout.align() <= MIN_ALIGN {
		return allocate(layout.size());
	}

	/* Allocate enough to be able to move the start to an aligned address. There always are at
	 * least MIN_ALIGN bytes in front of it, they store the original pointer. */
	const { assert!(size_of::<*mut u8>() <= MIN_ALIGN) };
	let original = allocate(layout.size() + layout.align());
	if original.is_null() {
		return original;
	}
	let ptr = original.add(layout.align() - original.addr() % layout.align());
	ptr.cast::<*mut u8>().sub(1).write(original);
	ptr
}

/// Returns null if `fallible` is set and the memory_limit would be exceeded. `ptr` remains valid
/// in this case.
#[inline]
unsafe fn reallocate(ptr: *mut u8, layout: Layout, new_size: usize, fallible: bool) -> *mut u8 {
	if layout.align() <= MIN_ALIGN {
		return if fallible { ferealloc!(ptr, new_size).cast() } else { erealloc!(ptr, new_size).cast() };
	}

	/* The offset of the aligned address might be a different one after erealloc(). */
	let new = allocate(Layout::from_size_align_unchecked(new_size, layout.align()), fallible);
	if !new.is_null() {
		new.copy_from_nonoverlapping(ptr, layout.size().min(new_size));
		GLOBAL.dealloc(ptr, layout);
	}
	new
}

/// The equivalent of femalloc() and ferealloc(): Exceeding the memory_limit is an error that is
/// returned to the caller, which can release everything and stop. Use this for every allocation
/// with a size that depends on the user. The try_reserve() of Vec and String is not suitable,
/// because an allocator cannot tell it apart from the functions that may not fail.
pub trait ReserveOrThrow {
	/// Same as reserve(). The size is checked as well. The fatal error is reported already if
	/// this fails.
	fn reserve_or_throw(&mut self, additional: usize) -> ZResult<()>;
}

impl<T> ReserveOrThrow for Vec<T> {
	#[inline]
	fn reserve_or_throw(&mut self, additional: usize) -> ZResult<()> {
		/* This always is the case for types without a size. */
		if self.capacity() - self.len() >= additional {
			return Ok(());
		}
		grow_or_throw(self, additional)
	}
}

fn grow_or_throw<T>(vec: &mut Vec<T>, additional: usize) -> ZResult<()> {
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
		return Err(out_of_memory());
	}

	/* SAFETY: Same as what the Vec would have received from the global allocator, which
	 * already released the previous memory. */
	unsafe {
		let old = ManuallyDrop::new(core::mem::take(vec));
		*vec = Vec::from_raw_parts(ptr.cast(), old.len(), capacity);
	}
	Ok(())
}

impl ReserveOrThrow for String {
	fn reserve_or_throw(&mut self, additional: usize) -> ZResult<()> {
		/* SAFETY: This does not modify the contents. */
		unsafe { self.as_mut_vec() }.reserve_or_throw(additional)
	}
}

/// To be used after a fallible allocation returned null: Report the fatal error.
#[cold]
fn out_of_memory() -> Thrown {
	unsafe { zend_handle_delayed_oom() };
	Thrown::new()
}
