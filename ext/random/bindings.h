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

/* Input for bindgen: The C headers used by the Rust version of the extension, in addition to
 * what is provided by Zend/rust/bindings.h. */

#include "php.h"

#include "php_random.h"
#include "php_random_csprng.h"
#include "php_random_zend_utils.h"
#include "random_glue.h"

#include "ext/standard/php_array.h"
#include "ext/standard/php_string.h"
#include "ext/standard/sha1.h"

#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <unistd.h>

enum {
	PHP_RUST_PHP_MT_RAND_MAX = PHP_MT_RAND_MAX,
};
