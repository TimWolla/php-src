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

/// EG(): `(*executor_globals()).exception`
#[cfg(not(zts))]
#[inline(always)]
pub fn executor_globals() -> *mut crate::zend_executor_globals {
	&raw mut crate::bindings::executor_globals
}

/// EG(): `(*executor_globals()).exception`
///
/// C reads the `_tsrm_ls_cache` thread-local directly, but `#[thread_local]` is not
/// available in stable Rust. Do what TSRMG() does for shared extensions instead.
#[cfg(zts)]
#[inline(always)]
pub fn executor_globals() -> *mut crate::zend_executor_globals {
	unsafe { tsrmg_bulk(crate::executor_globals_id).cast() }
}

/// TSRMG_BULK()
#[cfg(zts)]
#[inline(always)]
pub unsafe fn tsrmg_bulk(id: crate::ts_rsrc_id) -> *mut core::ffi::c_void {
	let storage: *mut *mut *mut core::ffi::c_void = crate::tsrm_get_ls_cache().cast();
	/* TSRM_UNSHUFFLE_RSRC_ID() */
	*(*storage).add(id as usize - 1)
}
