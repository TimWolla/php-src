--TEST--
Rust: A fallible allocation that exceeds the address space is a fatal error
--EXTENSIONS--
zend_test
--SKIPIF--
<?php
if (!function_exists('zend_test_rust_vec')) die('skip requires --enable-rust');
if (getenv("USE_ZEND_ALLOC") === "0") die("skip requires zmm");
?>
--FILE--
<?php

/* Everything remains usable. */
register_shutdown_function(function () {
    var_dump(zend_test_rust_vec(1000) >= 1000 * 8);
    var_dump(zend_test_rust_string(5));
});

zend_test_rust_string(PHP_INT_MAX);

echo "Not reached", PHP_EOL;

?>
--EXPECTF--

Fatal error: Possible integer overflow in memory allocation (%d * %d + 0) in %s on line %d
bool(true)
string(9) "0,1,2,3,4"
