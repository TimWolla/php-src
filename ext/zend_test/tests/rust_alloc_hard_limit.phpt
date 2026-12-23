--TEST--
Rust: Exceeding the hard memory limit with a Vec terminates the process
--EXTENSIONS--
zend_test
--SKIPIF--
<?php
if (!function_exists('zend_test_rust_vec')) die('skip requires --enable-rust');
if (getenv("USE_ZEND_ALLOC") === "0") die("skip requires zmm");
?>
--INI--
memory_limit=8M
--FILE--
<?php

register_shutdown_function(function () {
    echo "Not reached", PHP_EOL;
});

zend_test_rust_vec(PHP_INT_MAX);

echo "Not reached", PHP_EOL;

?>
--EXPECTF--
Hard memory limit of 16777216 bytes exhausted%S (tried to allocate %d bytes) in %s on line 7

Termsig=9
