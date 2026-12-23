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

/* Input for bindgen: The C headers that are made available to every extension by the "zend"
 * crate. Everything that is specific to an extension belongs into the bindings.h of that
 * extension instead. Bindings are generated at build time with the flags of the current
 * build, thus differences between NTS / ZTS, debug / release and the target platform are
 * accounted for. */

#include "php.h"

#include "Zend/zend_enum.h"
#include "Zend/zend_exceptions.h"

#include <stdlib.h>
#include <unistd.h>

/* bindgen is unable to evaluate macros that contain a cast. Unlike these it understands
 * enums, because they are evaluated by the compiler. */
enum {
	PHP_RUST_ZEND_MM_ALIGNMENT = ZEND_MM_ALIGNMENT,
};
