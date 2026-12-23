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
   | Authors: Rasmus Lerdorf <rasmus@php.net>                             |
   |          Zeev Suraski <zeev@php.net>                                 |
   |          Sascha Schumann <sascha@schumann.cx>                        |
   |          Pedro Melo <melo@ip.pt>                                     |
   |          Sterling Hughes <sterling@php.net>                          |
   |          Sammy Kaye Powers <me@sammyk.me>                            |
   |          Go Kudo <zeriyoshi@php.net>                                 |
   |                                                                      |
   | Based on code from: Richard J. Wagner <rjwagner@writeme.com>         |
   |                     Makoto Matsumoto <matumoto@math.keio.ac.jp>      |
   |                     Takuji Nishimura                                 |
   |                     Shawn Cokus <Cokus@math.washington.edu>          |
   |                     David Blackman                                   |
   |                     Sebastiano Vigna <vigna@acm.org>                 |
   |                     Melissa O'Neill <oneill@pcg-random.org>          |
   +----------------------------------------------------------------------+
*/

//! Macros and inline functions of php_random.h.

use zend::*;

pub const PHP_MT_RAND_MAX: zend_long = PHP_RUST_PHP_MT_RAND_MAX as zend_long; /* (1<<31) - 1 */

pub unsafe fn php_random_engine_from_obj(object: *mut zend_object) -> *mut php_random_engine {
	ZEND_CONTAINER_OF!(object, php_random_engine, std)
}

pub unsafe fn php_random_randomizer_from_obj(
	object: *mut zend_object,
) -> *mut php_random_randomizer {
	ZEND_CONTAINER_OF!(object, php_random_randomizer, std)
}

pub unsafe fn Z_RANDOM_ENGINE_P(zval: *mut zval) -> *mut php_random_engine {
	php_random_engine_from_obj(Z_OBJ_P(zval))
}

pub unsafe fn Z_RANDOM_RANDOMIZER_P(zval: *mut zval) -> *mut php_random_randomizer {
	php_random_randomizer_from_obj(Z_OBJ_P(zval))
}

/// `engine.algo->generate(engine.state)`
#[inline(always)]
pub unsafe fn algo_generate(engine: php_random_algo_with_state) -> php_random_result {
	((*engine.algo).generate.unwrap_unchecked())(engine.state)
}

/// `engine.algo->range(engine.state, min, max)`
#[inline(always)]
pub unsafe fn algo_range(
	engine: php_random_algo_with_state,
	min: zend_long,
	max: zend_long,
) -> zend_long {
	((*engine.algo).range.unwrap_unchecked())(engine.state, min, max)
}

#[cfg(not(zts))]
macro_rules! RANDOM_G {
	($member:ident) => {
		(*&raw mut zend::random_globals).$member
	};
}

#[cfg(zts)]
macro_rules! RANDOM_G {
	($member:ident) => {
		(*zend::TSRMG_BULK(zend::random_globals_id).cast::<zend::zend_random_globals>()).$member
	};
}

pub(crate) use RANDOM_G;
