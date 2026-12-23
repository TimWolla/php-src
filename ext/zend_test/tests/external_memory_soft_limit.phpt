--TEST--
zend_external_memory_add(): Exceeding the memory_limit is a fatal error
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

register_shutdown_function(function () {
    /* Nothing is counted if it is refused. */
    var_dump(memory_get_usage() < 5_000_000);
});

zend_test_external_memory_add(18_000_000, fallible: true);

echo "Not reached", PHP_EOL;

?>
--EXPECTF--

Fatal error: Allowed memory size of 16777216 bytes exhausted%S (tried to allocate 18000000 bytes) in %s on line %d
bool(true)
