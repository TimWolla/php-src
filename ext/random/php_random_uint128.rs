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
   |                                                                      |
   | Based on code from: Melissa O'Neill <oneill@pcg-random.org>          |
   +----------------------------------------------------------------------+
*/

//! Rust provides a 128 bit integer on every target, thus there is no need for the emulation
//! in php_random_uint128.h. php_random_uint128_t remains relevant at the boundary to C: It is
//! u128 if the C compiler supports __uint128_t and a struct with two halves if it does not.

use zend::php_random_uint128_t;

pub trait Uint128 {
	fn from_u128(num: u128) -> Self;
	fn to_u128(self) -> u128;
}

impl Uint128 for php_random_uint128_t {
	#[cfg(target_pointer_width = "64")]
	#[inline(always)]
	fn from_u128(num: u128) -> Self {
		num
	}

	#[cfg(target_pointer_width = "64")]
	#[inline(always)]
	fn to_u128(self) -> u128 {
		self
	}

	#[cfg(not(target_pointer_width = "64"))]
	#[inline(always)]
	fn from_u128(num: u128) -> Self {
		Self { hi: php_random_uint128_hi(num), lo: php_random_uint128_lo(num) }
	}

	#[cfg(not(target_pointer_width = "64"))]
	#[inline(always)]
	fn to_u128(self) -> u128 {
		php_random_uint128_constant(self.hi, self.lo)
	}
}

pub const fn php_random_uint128_hi(num: u128) -> u64 {
	(num >> 64) as u64
}

pub const fn php_random_uint128_lo(num: u128) -> u64 {
	num as u64
}

pub const fn php_random_uint128_constant(hi: u64, lo: u64) -> u128 {
	((hi as u128) << 64) + lo as u128
}

pub const fn php_random_uint128_add(num1: u128, num2: u128) -> u128 {
	num1.wrapping_add(num2)
}

pub const fn php_random_uint128_multiply(num1: u128, num2: u128) -> u128 {
	num1.wrapping_mul(num2)
}

pub const fn php_random_pcgoneseq128xslrr64_rotr64(num: u128) -> u64 {
	let v = php_random_uint128_hi(num) ^ php_random_uint128_lo(num);
	let s = (num >> 122) as u32;

	v.rotate_right(s)
}
