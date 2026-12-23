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
   | Authors: Arnaud Le Blanc <arnaud.lb@gmail.com>                       |
   |          Tim Düsterhus <timwolla@php.net>                            |
   +----------------------------------------------------------------------+
*/

/* The generated random_arginfo.h consists of static functions. Make them available to the
 * Rust version of the extension. Not used by the C version. */

#ifndef PHP_RANDOM_GLUE_H
# define PHP_RANDOM_GLUE_H

# include "php.h"

zend_class_entry *php_random_register_class_Random_Engine(void);
zend_class_entry *php_random_register_class_Random_CryptoSafeEngine(zend_class_entry *class_entry_Random_Engine);
zend_class_entry *php_random_register_class_Random_RandomError(zend_class_entry *class_entry_Error);
zend_class_entry *php_random_register_class_Random_BrokenRandomEngineError(zend_class_entry *class_entry_Random_RandomError);
zend_class_entry *php_random_register_class_Random_RandomException(zend_class_entry *class_entry_Exception);
zend_class_entry *php_random_register_class_Random_Engine_Mt19937(zend_class_entry *class_entry_Random_Engine);
zend_class_entry *php_random_register_class_Random_Engine_PcgOneseq128XslRr64(zend_class_entry *class_entry_Random_Engine);
zend_class_entry *php_random_register_class_Random_Engine_Xoshiro256StarStar(zend_class_entry *class_entry_Random_Engine);
zend_class_entry *php_random_register_class_Random_Engine_Secure(zend_class_entry *class_entry_Random_CryptoSafeEngine);
zend_class_entry *php_random_register_class_Random_Randomizer(void);
zend_class_entry *php_random_register_class_Random_IntervalBoundary(void);
void php_random_register_symbols(int module_number);

#endif /* PHP_RANDOM_GLUE_H */
