--TEST--
zend_external_memory_add(): Exceeding the hard memory limit terminates the process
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

zend_test_external_memory_add(40_000_000);

echo "Not reached", PHP_EOL;

?>
--EXPECTF--
Hard memory limit of 33554432 bytes exhausted%S (tried to allocate 40000000 bytes) in %s on line 3

Termsig=9
