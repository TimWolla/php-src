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
   | Authors: Tim Düsterhus <timwolla@php.net>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   +----------------------------------------------------------------------+
*/

//! Inline functions of php_random_csprng.h.

use crate::csprng::{self, CsprngError};
use core::mem::MaybeUninit;
use zend::*;

/// All of `bytes` is initialized on success.
pub fn php_random_bytes_throw(bytes: &mut [MaybeUninit<u8>]) -> ZResult<()> {
	csprng::bytes_ex(bytes).map_err(CsprngError::throw)
}

/// php_random_bytes_silent() for a single value.
pub fn php_random_value_silent<T: Pod>() -> Result<T, CsprngError> {
	csprng::value()
}

/// php_random_bytes_throw() for a single value.
pub fn php_random_value_throw<T: Pod>() -> ZResult<T> {
	csprng::value().map_err(CsprngError::throw)
}

pub fn php_random_int_throw(min: zend_long, max: zend_long) -> ZResult<zend_long> {
	csprng::int(min, max).map_err(CsprngError::throw)
}
