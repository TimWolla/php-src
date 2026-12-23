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
   |                                                                      |
   | Based on code from: Frédéric Goualard                                |
   | Corrected to handled appropriately random integers larger than 2^53  |
   | converted to double precision floats, and to avoid overflows for     |
   | large gammas.                                                        |
   +----------------------------------------------------------------------+
*/

use crate::bindings::{self, php_random_algo_with_state};
use crate::php_random::Engine;
use crate::random::range64;
use zend::{Php, assert_matches_header};

/* This file implements the γ-section algorithm as published in:
 *
 * Drawing Random Floating-Point Numbers from an Interval. Frédéric
 * Goualard, ACM Trans. Model. Comput. Simul., 32:3, 2022.
 * https://doi.org/10.1145/3503512
 */

/* There are no hexadecimal floating point literals in Rust: 0x1p+2 and 0x1p-2. */
const P2: f64 = 4.0;
const M2: f64 = 0.25;
fn nextafter(from: f64, to: f64) -> f64 {
	unsafe { bindings::nextafter(from, to) }
}

fn ceil(x: f64) -> f64 {
	unsafe { bindings::ceil(x) }
}

fn gamma_low(x: f64) -> f64 {
	x - nextafter(x, -f64::MAX)
}

fn gamma_high(x: f64) -> f64 {
	nextafter(x, f64::MAX) - x
}

fn gamma_max(x: f64, y: f64) -> f64 {
	if x.abs() > y.abs() { gamma_high(x) } else { gamma_low(y) }
}

/// Returns (vhi, vlo)
fn splitint64(v: u64) -> (f64, f64) {
	((v >> 2) as f64, (v & 0x3) as f64)
}

fn ceilint(a: f64, b: f64, g: f64) -> u64 {
	let s = b / g - a / g;
	let e = if a.abs() <= b.abs() {
		-a / g - (s - b / g)
	} else {
		b / g - (s + a / g)
	};

	let si = ceil(s);

	/* Casting an out of range float is UB in C, but saturates in Rust. This is
	 * reachable: For min = max = -f64::MAX s is NaN, which is cast to 0 in Rust
	 * and commonly to 1 << 63 in C on x86-64. */
	if s != si { si as u64 } else { (si as u64).wrapping_add((e > 0.0) as u64) }
}

/// min + k * g, without overflowing in between
fn from_min(min: f64, k: u64, g: f64) -> f64 {
	let (k_hi, k_lo) = splitint64(k);

	P2 * (min * M2 + k_hi * g) + k_lo * g
}

/// max - k * g, without overflowing in between
fn from_max(max: f64, k: u64, g: f64) -> f64 {
	let (k_hi, k_lo) = splitint64(k);

	P2 * (max * M2 - k_hi * g) - k_lo * g
}

/// If an exception is thrown C continues with 0, thus returning a regular float.
fn random_range64(engine: Engine, umax: u64) -> u64 {
	range64(engine, umax).unwrap_or(0)
}

pub fn closed_open(engine: Engine, min: f64, max: f64) -> f64 {
	let g = gamma_max(min, max);
	let hi = ceilint(min, max, g);

	if max <= min || hi < 1 {
		return f64::NAN;
	}

	let k = 1 + random_range64(engine, hi - 1); /* [1, hi] */

	if min.abs() <= max.abs() {
		if k == hi { min } else { from_max(max, k, g) }
	} else {
		from_min(min, k - 1, g)
	}
}

pub fn closed_closed(engine: Engine, min: f64, max: f64) -> f64 {
	let g = gamma_max(min, max);
	let hi = ceilint(min, max, g);

	if max < min {
		return f64::NAN;
	}

	let k = random_range64(engine, hi); /* [0, hi] */

	if min.abs() <= max.abs() {
		if k == hi { min } else { from_max(max, k, g) }
	} else {
		if k == hi { max } else { from_min(min, k, g) }
	}
}

pub fn open_closed(engine: Engine, min: f64, max: f64) -> f64 {
	let g = gamma_max(min, max);
	let hi = ceilint(min, max, g);

	if max <= min || hi < 1 {
		return f64::NAN;
	}

	let k = random_range64(engine, hi - 1); /* [0, hi - 1] */

	if min.abs() <= max.abs() {
		from_max(max, k, g)
	} else {
		if k == hi - 1 { max } else { from_min(min, k + 1, g) }
	}
}

pub fn open_open(engine: Engine, min: f64, max: f64) -> f64 {
	let g = gamma_max(min, max);
	let hi = ceilint(min, max, g);

	if max <= min || hi < 2 {
		return f64::NAN;
	}

	let k = 1 + random_range64(engine, hi - 2); /* [1, hi - 1] */

	if min.abs() <= max.abs() { from_max(max, k, g) } else { from_min(min, k, g) }
}

/* The C API */

assert_matches_header!(
	php_random_gammasection_closed_open,
	php_random_gammasection_closed_closed,
	php_random_gammasection_open_closed,
	php_random_gammasection_open_open,
);

macro_rules! export {
	($($name:ident => $function:ident),* $(,)?) => { $(
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name(engine: php_random_algo_with_state, min: f64, max: f64) -> f64 {
			$function(unsafe { Engine::from_raw(Php::assume(), engine) }, min, max)
		}
	)* };
}

export! {
	php_random_gammasection_closed_open => closed_open,
	php_random_gammasection_closed_closed => closed_closed,
	php_random_gammasection_open_closed => open_closed,
	php_random_gammasection_open_open => open_open,
}
