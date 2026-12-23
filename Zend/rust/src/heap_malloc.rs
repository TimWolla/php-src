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

//! The global allocator with the feature "std".

use crate::*;
use core::alloc::{GlobalAlloc, Layout};
#[cfg(not(zts))]
use core::sync::atomic::{AtomicIsize, Ordering};
use std::alloc::System;

/// Has everything in Rust allocate with malloc() and count towards the `memory_limit`.
///
/// ZendMM itself is not suitable: "std" and the crates that make use of it keep memory in statics
/// and thread-local variables, which outlive the request, and allocate in other threads.
///
/// Exceeding the limit has the same effect as for emalloc(): It succeeds, but results in a fatal
/// error once the current function returns. Exceeding the hard limit immediately terminates the
/// process. As a Vec grows by doubling its capacity, the former quickly turns into the latter. Use
/// ReserveOrThrow if the size is not known to be small.
///
/// Memory counts towards the request that allocates it. It is not released at the end of
/// the request, thus anything that is leaked is leaked for good.
struct CountedMalloc;

#[global_allocator]
static GLOBAL: CountedMalloc = CountedMalloc;

/* SAFETY: Everything is forwarded to System. */
unsafe impl GlobalAlloc for CountedMalloc {
	#[inline]
	unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
		allocate(layout, false)
	}

	#[inline]
	unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
		allocate_with(layout, false, |layout| System.alloc_zeroed(layout))
	}

	#[inline]
	unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
		System.dealloc(ptr, layout);
		uncount(footprint(layout.size()));
	}

	#[inline]
	unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
		reallocate(ptr, layout, new_size, false)
	}
}

/// Returns null if `fallible` is set and the memory_limit would be exceeded.
#[inline]
pub unsafe fn allocate(layout: Layout, fallible: bool) -> *mut u8 {
	allocate_with(layout, fallible, |layout| System.alloc(layout))
}

#[inline]
unsafe fn allocate_with(layout: Layout, fallible: bool, allocate: impl FnOnce(Layout) -> *mut u8) -> *mut u8 {
	let size = footprint(layout.size());
	if !count(size, fallible) {
		return core::ptr::null_mut();
	}
	let ptr = allocate(layout);
	if ptr.is_null() {
		uncount(size);
		malloc_failed(fallible);
	}
	ptr
}

/// Returns null if `fallible` is set and the memory_limit would be exceeded. `ptr` remains valid
/// in this case.
#[inline]
pub unsafe fn reallocate(ptr: *mut u8, layout: Layout, new_size: usize, fallible: bool) -> *mut u8 {
	let old = footprint(layout.size());
	let new = footprint(new_size);
	if new > old && !count(new - old, fallible) {
		return core::ptr::null_mut();
	}
	let new_ptr = System.realloc(ptr, layout, new_size);
	if new_ptr.is_null() {
		if new > old {
			uncount(new - old);
		}
		malloc_failed(fallible);
	} else if new < old {
		uncount(old - new);
	}
	new_ptr
}

/// The system is out of memory. An infallible allocation is terminated by "std".
#[cold]
unsafe fn malloc_failed(fallible: bool) {
	if fallible {
		zend_mm_delayed_error_or_panic(true, c"Out of memory".as_ptr());
	}
}

/// What malloc() actually needs for an allocation. A Box of a single byte requires 32 bytes, just
/// using the size would allow for bypassing the memory_limit.
#[inline]
const fn footprint(size: usize) -> usize {
	/* This is what glibc does. It is a good approximation for others. */
	let size = (size + size_of::<usize>() + 15) & !15;
	if size < 32 { 32 } else { size }
}

/// Allocated minus released by other threads. This is taken into account by the next allocation of
/// the thread of PHP. In ZTS it is unknown which request a thread belongs to.
#[cfg(not(zts))]
static OTHER_THREADS: AtomicIsize = AtomicIsize::new(0);

/// Returns false if `fallible` is set and the memory_limit would be exceeded.
#[inline]
#[must_use]
fn count(size: usize, fallible: bool) -> bool {
	match unsafe { zend_external_memory_add(size, fallible) } {
		ZEND_EXTERNAL_MEMORY_REFUSED => return false,
		#[cfg(not(zts))]
		ZEND_EXTERNAL_MEMORY_NO_HEAP => {
			OTHER_THREADS.fetch_add(size as isize, Ordering::Relaxed);
		}
		#[cfg(not(zts))]
		ZEND_EXTERNAL_MEMORY_COUNTED if OTHER_THREADS.load(Ordering::Relaxed) != 0 => count_other_threads(),
		_ => {}
	}
	true
}

#[inline]
fn uncount(size: usize) {
	let _result = unsafe { zend_external_memory_sub(size) };
	#[cfg(not(zts))]
	if _result == ZEND_EXTERNAL_MEMORY_NO_HEAP {
		OTHER_THREADS.fetch_sub(size as isize, Ordering::Relaxed);
	}
}

#[cfg(not(zts))]
#[cold]
fn count_other_threads() {
	let size = OTHER_THREADS.swap(0, Ordering::Relaxed);
	unsafe {
		if size > 0 {
			zend_external_memory_add(size.unsigned_abs(), false);
		} else {
			zend_external_memory_sub(size.unsigned_abs());
		}
	}
}
