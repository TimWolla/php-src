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

use core::ffi::{c_char, c_int, c_long, c_void};
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicI32, Ordering};
use zend::*;

/* The other operating systems supported by csprng.c are not ported yet. */
#[cfg(not(target_os = "linux"))]
compile_error!("The Rust version of ext/random/ currently supports Linux only");

static random_fd: AtomicI32 = AtomicI32::new(-1);

unsafe fn errno() -> &'static mut c_int {
	&mut *__errno_location()
}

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
	let mut read_bytes: usize = 0;

	/* Linux getrandom(2) syscall
	 * Being a syscall, implemented in the kernel, getrandom offers higher quality output
	 * compared to the arc4random api albeit a fallback to /dev/urandom is considered.
	 */
	while read_bytes < size {
		/* Below, (bytes + read_bytes)  is pointer arithmetic.

		   bytes   read_bytes  size
		     |      |           |
		    [#######=============] (we're going to write over the = region)
		             \\\\\\\\\\\\\
		              amount_to_read
		*/
		let amount_to_read = size - read_bytes;

		*errno() = 0;
		let n = syscall(
			SYS_getrandom as c_long,
			bytes.byte_add(read_bytes),
			amount_to_read,
			0 as c_int,
		);

		if n == -1 {
			if *errno() == ENOSYS as c_int {
				/* This can happen if PHP was compiled against a newer kernel where getrandom()
				 * is available, but then runs on an older kernel without getrandom(). If this
				 * happens we simply fall back to reading from /dev/urandom. */
				ZEND_ASSERT!(read_bytes == 0);
				break;
			} else if *errno() == EINTR as c_int || *errno() == EAGAIN as c_int {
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
			*errno() = 0;
			fd = open(c"/dev/urandom".as_ptr(), O_RDONLY as c_int);
			if fd < 0 {
				if *errno() != 0 {
					ap_php_snprintf(errstr, errstr_size, c"Cannot open /dev/urandom: %s".as_ptr(), strerror(*errno()));
				} else {
					ap_php_snprintf(errstr, errstr_size, c"Cannot open /dev/urandom".as_ptr());
				}
				return FAILURE;
			}

			*errno() = 0;
			/* Does the file exist and is it a character device? */
			let mut st = MaybeUninit::<stat>::uninit();
			if fstat(fd, st.as_mut_ptr()) != 0
				|| ((*st.as_ptr()).st_mode & S_IFMT) != S_IFCHR
			{
				close(fd);
				if *errno() != 0 {
					ap_php_snprintf(errstr, errstr_size, c"Error reading from /dev/urandom: %s".as_ptr(), strerror(*errno()));
				} else {
					ap_php_snprintf(errstr, errstr_size, c"Error reading from /dev/urandom".as_ptr());
				}
				return FAILURE;
			}
			if let Err(actual) = random_fd.compare_exchange(-1, fd, Ordering::SeqCst, Ordering::SeqCst) {
				close(fd);
				fd = actual;
			}
		}

		read_bytes = 0;
		while read_bytes < size {
			*errno() = 0;
			let n = read(fd, bytes.byte_add(read_bytes), size - read_bytes);

			if n <= 0 {
				if *errno() != 0 {
					ap_php_snprintf(errstr, errstr_size, c"Could not gather sufficient random data: %s".as_ptr(), strerror(*errno()));
				} else {
					ap_php_snprintf(errstr, errstr_size, c"Could not gather sufficient random data".as_ptr());
				}
				return FAILURE;
			}

			read_bytes += n as usize;
		}
	}

	SUCCESS
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_bytes(
	bytes: *mut c_void,
	size: usize,
	should_throw: bool,
) -> zend_result {
	let mut errstr = MaybeUninit::<[c_char; 128]>::uninit();
	let errstr_ptr: *mut c_char = errstr.as_mut_ptr().cast();
	let result = php_random_bytes_ex(bytes, size, errstr_ptr, size_of_val(&errstr));

	if result == FAILURE && should_throw {
		zend_throw_exception(random_ce_Random_RandomException, errstr_ptr, 0);
	}

	result
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_int(
	min: zend_long,
	max: zend_long,
	result: *mut zend_long,
	should_throw: bool,
) -> zend_result {
	let mut umax: zend_ulong;
	let mut trial: zend_ulong = 0;

	if min == max {
		*result = min;
		return SUCCESS;
	}

	umax = (max as zend_ulong).wrapping_sub(min as zend_ulong);

	if php_random_bytes((&raw mut trial).cast(), size_of_val(&trial), should_throw) == FAILURE {
		return FAILURE;
	}

	/* Special case where no modulus is required */
	if umax == ZEND_ULONG_MAX {
		*result = trial as zend_long;
		return SUCCESS;
	}

	/* Increment the max so the range is inclusive of max */
	umax += 1;

	/* Powers of two are not biased */
	if (umax & (umax - 1)) != 0 {
		/* Ceiling under which ZEND_LONG_MAX % max == 0 */
		let limit = ZEND_ULONG_MAX - (ZEND_ULONG_MAX % umax) - 1;

		/* Discard numbers over the limit to avoid modulo bias */
		while trial > limit {
			if php_random_bytes((&raw mut trial).cast(), size_of_val(&trial), should_throw) == FAILURE {
				return FAILURE;
			}
		}
	}

	*result = (trial % umax).wrapping_add(min as zend_ulong) as zend_long;
	SUCCESS
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn php_random_csprng_shutdown() {
	let fd = random_fd.swap(-1, Ordering::SeqCst);
	if fd != -1 {
		close(fd);
	}
}
