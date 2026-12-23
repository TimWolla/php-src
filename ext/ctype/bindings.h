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

#include "ext/standard/info.h"

#include <ctype.h>
