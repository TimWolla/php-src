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

use crate::bindings::{self, stat, *};
use crate::php_random::RandomException;
use core::ffi::{CStr, c_char, c_int, c_long, c_void};
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicI32, Ordering};
use zend::*;

/* The other operating systems supported by csprng.c are not ported yet. */
#[cfg(not(target_os = "linux"))]
compile_error!("The Rust version of ext/random/ currently supports Linux only");

static random_fd: AtomicI32 = AtomicI32::new(-1);

fn errno() -> c_int {
	unsafe { *__errno_location() }
}

fn clear_errno() {
	unsafe { *__errno_location() = 0 };
}

fn getrandom(dest: &mut [MaybeUninit<u8>]) -> c_long {
	unsafe { syscall(SYS_getrandom as c_long, dest.as_mut_ptr(), dest.len(), 0 as c_int) }
}

fn open(path: &CStr) -> c_int {
	unsafe { bindings::open(path.as_ptr(), O_RDONLY as c_int) }
}

fn is_character_device(fd: c_int) -> bool {
	let mut st = MaybeUninit::<stat>::uninit();
	unsafe { fstat(fd, st.as_mut_ptr()) == 0 && ((*st.as_ptr()).st_mode & S_IFMT) == S_IFCHR }
}

fn read(fd: c_int, dest: &mut [MaybeUninit<u8>]) -> isize {
	unsafe { bindings::read(fd, dest.as_mut_ptr().cast(), dest.len()) }
}

fn close(fd: c_int) {
	unsafe { bindings::close(fd) };
}

/// The CSPRNG is unavailable. The C API provides this as an error string.
pub struct CsprngError {
	message: &'static CStr,
	errno: c_int,
}

impl CsprngError {
	fn new(message: &'static CStr) -> Self {
		Self { message, errno: errno() }
	}

	fn write_to(&self, errstr: &mut [MaybeUninit<u8>]) {
		let (ptr, len) = (errstr.as_mut_ptr().cast::<c_char>(), errstr.len());
		unsafe {
			if self.errno != 0 {
				ap_php_snprintf(ptr, len, c"%s: %s".as_ptr(), self.message.as_ptr(), strerror(self.errno));
			} else {
				ap_php_snprintf(ptr, len, c"%s".as_ptr(), self.message.as_ptr());
			}
		}
	}

	/// Calls `f` with the error string.
	pub fn with_message<T>(&self, f: impl FnOnce(&CStr) -> T) -> T {
		let mut errstr = [MaybeUninit::<u8>::uninit(); 128];
		self.write_to(&mut errstr);
		f(unsafe { CStr::from_ptr(errstr.as_ptr().cast()) })
	}

	#[cold]
	pub fn throw(self, php: Php) -> Thrown {
		self.with_message(|message| throw_exception(php, RandomException(), message, 0))
	}
}

/// php_random_bytes(), all of `bytes` is initialized on success.
pub fn fill(bytes: &mut [MaybeUninit<u8>]) -> Result<(), CsprngError> {
	let size = bytes.len();
	let mut read_bytes: usize = 0;

	/* Linux getrandom(2) syscall
	 * Being a syscall, implemented in the kernel, getrandom offers higher quality output
	 * compared to the arc4random api albeit a fallback to /dev/urandom is considered.
	 */
	while read_bytes < size {
		clear_errno();
		let n = getrandom(&mut bytes[read_bytes..]);

		if n == -1 {
			if errno() == ENOSYS as c_int {
				/* This can happen if PHP was compiled against a newer kernel where getrandom()
				 * is available, but then runs on an older kernel without getrandom(). If this
				 * happens we simply fall back to reading from /dev/urandom. */
				debug_assert!(read_bytes == 0);
				break;
			} else if errno() == EINTR as c_int || errno() == EAGAIN as c_int {
				/* Try again */
				continue;
			} else {
				/* If the syscall fails, fall back to reading from /dev/urandom */
				break;
			}
		}

		read_bytes += n as usize;
	}

	if read_bytes < size {
		let mut fd = random_fd.load(Ordering::SeqCst);

		if fd < 0 {
			clear_errno();
			fd = open(c"/dev/urandom");
			if fd < 0 {
				return Err(CsprngError::new(c"Cannot open /dev/urandom"));
			}

			clear_errno();
			/* Does the file exist and is it a character device? */
			if !is_character_device(fd) {
				close(fd);
				return Err(CsprngError::new(c"Error reading from /dev/urandom"));
			}
			if let Err(actual) = random_fd.compare_exchange(-1, fd, Ordering::SeqCst, Ordering::SeqCst) {
				close(fd);
				fd = actual;
			}
		}

		read_bytes = 0;
		while read_bytes < size {
			clear_errno();
			let n = read(fd, &mut bytes[read_bytes..]);

			if n <= 0 {
				return Err(CsprngError::new(c"Could not gather sufficient random data"));
			}

			read_bytes += n as usize;
		}
	}

	Ok(())
}

/// php_random_bytes() for a single value.
pub fn value<T: Pod>() -> Result<T, CsprngError> {
	let mut value = MaybeUninit::<T>::uninit();
	/* SAFETY: The bytes are initialized on success and every bit pattern is valid. */
	unsafe {
		fill(bytes_from_raw_mut(value.as_mut_ptr().cast(), size_of::<T>()))?;
		Ok(value.assume_init())
	}
}

/// A random seed for an engine.
pub fn seed<T: Pod>(php: Php) -> ZResult<T> {
	value()
		.map_err(|error| error.throw(php))
		.map_err(|_| throw_exception(php, RandomException(), c"Failed to generate a random seed", 0))
}

/// php_random_int()
pub fn int(min: zend_long, max: zend_long) -> Result<zend_long, CsprngError> {
	if min == max {
		return Ok(min);
	}

	let umax = (max as zend_ulong).wrapping_sub(min as zend_ulong);
	let mut trial: zend_ulong = value()?;

	/* Special case where no modulus is required */
	if umax == zend_ulong::MAX {
		return Ok(trial as zend_long);
	}

	/* Increment the max so the range is inclusive of max */
	let umax = umax + 1;

	/* Powers of two are not biased */
	if !umax.is_power_of_two() {
		/* Ceiling under which ZEND_ULONG_MAX % max == 0 */
		let limit = zend_ulong::MAX - (zend_ulong::MAX % umax) - 1;

		/* Discard numbers over the limit to avoid modulo bias */
		while trial > limit {
			trial = value()?;
		}
	}

	Ok((trial % umax).wrapping_add(min as zend_ulong) as zend_long)
}

pub fn shutdown() {
	let fd = random_fd.swap(-1, Ordering::SeqCst);
	if fd != -1 {
		close(fd);
	}
}

/* The C API */

assert_matches_header!(
	php_random_bytes_ex,
	php_random_bytes,
	php_random_int,
	php_random_csprng_shutdown,
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bytes_ex(
	bytes: *mut c_void,
	size: usize,
	errstr: *mut c_char,
	errstr_size: usize,
) -> zend_result {
	match fill(unsafe { bytes_from_raw_mut(bytes, size) }) {
		Ok(()) => SUCCESS,
		Err(error) => {
			error.write_to(unsafe { bytes_from_raw_mut(errstr.cast(), errstr_size) });
			FAILURE
		}
	}
}

/// Turns the error into an exception if this is requested.
///
/// # Safety
/// `should_throw` must be set only within a call from the engine, see Php::assume().
unsafe fn into_zend_result(result: Result<(), CsprngError>, should_throw: bool) -> zend_result {
	match result {
		Ok(()) => SUCCESS,
		Err(error) => {
			if should_throw {
				let _ = error.throw(unsafe { Php::assume() });
			}
			FAILURE
		}
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bytes(bytes: *mut c_void, size: usize, should_throw: bool) -> zend_result {
	unsafe { into_zend_result(fill(bytes_from_raw_mut(bytes, size)), should_throw) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_int(
	min: zend_long,
	max: zend_long,
	result: *mut zend_long,
	should_throw: bool,
) -> zend_result {
	unsafe { into_zend_result(int(min, max).map(|value| *result = value), should_throw) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_csprng_shutdown() {
	shutdown();
}
