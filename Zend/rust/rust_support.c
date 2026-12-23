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


#include "Zend/zend_portability.h"

#include <stdlib.h>

/* The precompiled "core" library that is distributed with rustc supports unwinding and
 * references this symbol, which is provided by "std" otherwise. There is no unwinding in
 * PHP, thus it is never called. It is defined in C, because Rust would export it. */
void rust_eh_personality(void);

void rust_eh_personality(void)
{
	abort();
}
