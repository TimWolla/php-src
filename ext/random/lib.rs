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

//! ext/random/ in Rust. This is a port of the C implementation that intentionally stays
//! close to the original: Each .rs file corresponds to the .c file of the same name.
//!
//! `use zend::*` is the equivalent of including the headers. This includes the functions
//! in php_random.h: Just like in C they are called by means of their external declaration,
//! unless they are defined in the same file.
#![no_std]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]

mod csprng;
mod engine_mt19937;
mod engine_pcgoneseq128xslrr64;
mod engine_secure;
mod engine_user;
mod engine_xoshiro256starstar;
mod gammasection;
mod php_random;
mod php_random_csprng;
mod php_random_uint128;
mod random;
mod randomizer;
mod zend_utils;
