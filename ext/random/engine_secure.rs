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
   | Authors: Sammy Kaye Powers <me@sammyk.me>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   +----------------------------------------------------------------------+
*/

use crate::bindings::*;
use crate::csprng;
use crate::php_random::*;
use zend::*;

/// The engine does not have any state.
pub struct Secure;

/* SAFETY: ALGO is defined for it below. */
unsafe impl Algo for Secure {
	const ALGO: &'static php_random_algo = &php_random_algo_secure;

	fn generate(&mut self, php: Php) -> php_random_result {
		let r: zend_ulong = csprng::value().map_err(|error| error.throw(php)).unwrap_or(0);

		php_random_result {
			size: size_of::<zend_ulong>(),
			result: r as u64,
		}
	}

	fn range(engine: Engine, min: zend_long, max: zend_long) -> zend_long {
		csprng::int(min, max).map_err(|error| error.throw(engine.php())).unwrap_or(0)
	}
}

#[unsafe(no_mangle)]
pub static php_random_algo_secure: php_random_algo = php_random_algo_for::<Secure>();
