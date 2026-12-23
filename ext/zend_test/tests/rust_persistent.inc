<?php

$strings = zend_test_rust_persistent('first');
echo "Request ", (count($strings) + 2) / 3, PHP_EOL;

/* Persistent memory does not count towards the usage of the request. */
$large = str_repeat('x', 1_000_000);
$before = memory_get_usage();
zend_test_rust_persistent($large);
var_dump(memory_get_usage() === $before);

$strings = zend_test_rust_persistent('last');
echo count($strings), PHP_EOL;
foreach (array_chunk($strings, 3) as $chunk) {
    var_dump($chunk === ['first', $large, 'last']);
}

/* A fatal error neither affects the persistent memory nor the next request. */
zend_test_rust_vec_fallible(PHP_INT_MAX);
