--TEST--
Rust: The types in zend::persistent outlive the request
--EXTENSIONS--
zend_test
--SKIPIF--
<?php
if (!function_exists('zend_test_rust_vec')) die('skip requires --enable-rust');
if (getenv("USE_ZEND_ALLOC") === "0") die("skip requires zmm");
if (!function_exists('shell_exec')) die('skip shell_exec() is not available');
?>
--FILE--
<?php

$php = getenv('TEST_PHP_EXECUTABLE_ESCAPED');
$args = getenv('TEST_PHP_EXTRA_ARGS');
$file = escapeshellarg(__DIR__ . '/rust_persistent.inc');

echo shell_exec("$php $args -d memory_limit=16M --repeat 3 $file 2>&1");

?>
--EXPECTF--
Executing for the first time...
Request 1
bool(true)
3
bool(true)

Fatal error: Allowed memory size of 16777216 bytes exhausted%S (tried to allocate %d bytes) in %srust_persistent.inc on line %d
Finished execution, repeating...
Request 2
bool(true)
6
bool(true)
bool(true)

Fatal error: Allowed memory size of 16777216 bytes exhausted%S (tried to allocate %d bytes) in %srust_persistent.inc on line %d
Finished execution, repeating...
Request 3
bool(true)
9
bool(true)
bool(true)
bool(true)

Fatal error: Allowed memory size of 16777216 bytes exhausted%S (tried to allocate %d bytes) in %srust_persistent.inc on line %d
