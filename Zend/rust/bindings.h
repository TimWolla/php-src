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

/* Input for bindgen: Every C header that is made available to Rust. Bindings are
 * generated at build time with the flags of the current build, thus differences
 * between NTS / ZTS, debug / release and the target platform are accounted for. */

#include "php.h"

#include "Zend/zend_enum.h"
#include "Zend/zend_exceptions.h"

#include "ext/random/php_random.h"
#include "ext/random/php_random_csprng.h"
#include "ext/random/php_random_zend_utils.h"
#include "ext/random/random_glue.h"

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

/* bindgen is unable to evaluate macros that contain a cast. Unlike these it understands
 * enums, because they are evaluated by the compiler. */
enum {
	PHP_RUST_ZEND_MM_ALIGNMENT = ZEND_MM_ALIGNMENT,
	PHP_RUST_PHP_MT_RAND_MAX = PHP_MT_RAND_MAX,
};
