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

//! The global allocator without the feature "std".

use crate::*;
use core::alloc::{GlobalAlloc, Layout};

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
pub unsafe fn allocate(layout: Layout, fallible: bool) -> *mut u8 {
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
pub unsafe fn reallocate(ptr: *mut u8, layout: Layout, new_size: usize, fallible: bool) -> *mut u8 {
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
