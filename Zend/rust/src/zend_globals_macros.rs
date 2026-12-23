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

#[cfg(not(zts))]
#[inline(always)]
#[doc(hidden)]
pub fn executor_globals() -> *mut crate::zend_executor_globals {
	&raw mut crate::executor_globals
}

/// C reads the `_tsrm_ls_cache` thread-local directly, but `#[thread_local]` is not
/// available in stable Rust. Do what TSRMG() does for shared extensions instead.
#[cfg(zts)]
#[inline(always)]
#[doc(hidden)]
pub fn executor_globals() -> *mut crate::zend_executor_globals {
	unsafe { tsrmg_bulk(crate::executor_globals_id).cast() }
}

#[cfg(zts)]
#[inline(always)]
#[doc(hidden)]
pub unsafe fn tsrmg_bulk(id: crate::ts_rsrc_id) -> *mut core::ffi::c_void {
	let storage: *mut *mut *mut core::ffi::c_void = crate::tsrm_get_ls_cache().cast();
	/* TSRM_UNSHUFFLE_RSRC_ID() */
	*(*storage).add(id as usize - 1)
}

#[cfg(zts)]
pub use tsrmg_bulk as TSRMG_BULK;

#[macro_export]
macro_rules! EG {
	($member:ident) => {
		(*$crate::EG_ptr()).$member
	};
}
