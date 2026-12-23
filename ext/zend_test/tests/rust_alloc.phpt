--TEST--
Rust: Vec and String are allocated with ZendMM
--EXTENSIONS--
zend_test
--SKIPIF--
<?php
if (!function_exists('zend_test_rust_vec')) die('skip requires --enable-rust');
if (getenv("USE_ZEND_ALLOC") === "0") die("skip requires zmm");
?>
--FILE--
<?php

$functions = [
    'zend_test_rust_vec' => 8,
    'zend_test_rust_vec_fallible' => 8,
    'zend_test_rust_vec_overaligned' => 64,
    'zend_test_rust_vec_overaligned_fallible' => 64,
];

foreach ($functions as $function => $size) {
    echo $function, PHP_EOL;
    foreach ([0, 1, 100, 100_000] as $elements) {
        /* Warm up everything that is allocated once, for example the runtime caches. */
        $function($elements);

        $before = memory_get_usage();
        $used = $function($elements);
        $after = memory_get_usage();

        /* A Vec at most doubles its capacity. */
        var_dump($elements === 0 ? $used === 0 : $used >= $elements * $size);
        var_dump($used <= max(4, $elements * 2) * $size + 4096);
        var_dump($after === $before);
    }
}

echo "zend_test_rust_string", PHP_EOL;
var_dump(zend_test_rust_string(0));
var_dump(zend_test_rust_string(1));
var_dump(zend_test_rust_string(12));
var_dump(zend_test_rust_string(100_000) === implode(',', range(0, 99_999)));

$before = memory_get_usage();
zend_test_rust_string(100_000);
var_dump(memory_get_usage() === $before);
memory_reset_peak_usage();
zend_test_rust_string(100_000);
/* At least the 24 bytes of each String itself and the 8 bytes for its content. */
var_dump(memory_get_peak_usage() - $before >= 100_000 * (24 + 8));

?>
--EXPECT--
zend_test_rust_vec
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
zend_test_rust_vec_fallible
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
zend_test_rust_vec_overaligned
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
zend_test_rust_vec_overaligned_fallible
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
bool(true)
zend_test_rust_string
string(0) ""
string(1) "0"
string(25) "0,1,2,3,4,5,6,7,8,9,10,11"
bool(true)
bool(true)
bool(true)
