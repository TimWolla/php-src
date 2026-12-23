--TEST--
zend_external_memory_add(): Memory is part of the usage and may be released by a later request
--EXTENSIONS--
zend_test
--SKIPIF--
<?php
if (getenv("USE_ZEND_ALLOC") === "0" && !getenv("USE_TRACKED_ALLOC")) die("skip requires zmm");
?>
--INI--
memory_limit=16M
--FILE--
<?php

$usage = memory_get_usage();
$real = memory_get_usage(true);

var_dump(zend_test_external_memory_add(5_000_000));
var_dump(memory_get_usage() - $usage >= 5_000_000);
var_dump(memory_get_usage(true) - $real >= 5_000_000);

zend_test_external_memory_sub(5_000_000);
var_dump(memory_get_usage() - $usage < 100_000);
var_dump(memory_get_peak_usage() - $usage >= 5_000_000);

/* More than what was added by this request. */
zend_test_external_memory_sub(5_000_000);
var_dump(abs(memory_get_usage() - $usage) < 100_000);

/* Leaves less than what is needed for the string. */
zend_test_external_memory_add(10_000_000);
str_repeat('x', 8_000_000);

echo "Not reached", PHP_EOL;

?>
--EXPECTF--
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)

Fatal error: Allowed memory size of 16777216 bytes exhausted%S (tried to allocate %d bytes) in %s on line %d
