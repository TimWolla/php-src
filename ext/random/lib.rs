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
   |          Tim Düsterhus <timwolla@php.net>                            |
   +----------------------------------------------------------------------+
*/

//! ext/random/ in Rust. Each .rs file corresponds to the .c file of the same name and
//! php_random.rs corresponds to php_random.h.
//!
//! The functions of the C API are defined at the end of each file. They are thin wrappers for
//! use by C code, Rust code calls the underlying functions instead.
#![no_std]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]

zend::include_bindings!("random");

mod csprng;
mod engine_mt19937;
mod engine_pcgoneseq128xslrr64;
mod engine_secure;
mod engine_user;
mod engine_xoshiro256starstar;
mod gammasection;
mod php_random;
mod random;
mod randomizer;
mod zend_utils;
