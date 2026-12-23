PHP_ARG_ENABLE([ctype],
  [whether to enable ctype functions],
  [AS_HELP_STRING([--disable-ctype],
    [Disable ctype functions])],
  [yes])

if test "$PHP_CTYPE" != "no"; then
  AC_DEFINE([HAVE_CTYPE], [1],
    [Define to 1 if the PHP extension 'ctype' is available.])
  AS_VAR_IF([PHP_RUST], [yes],
    [php_ctype_sources="ctype_glue.c"],
    [php_ctype_sources="ctype.c"])
  PHP_NEW_EXTENSION([ctype], [$php_ctype_sources], [$ext_shared])
  AS_VAR_IF([PHP_RUST], [yes], [PHP_ADD_RUST_CRATE([ctype], [$ext_shared])])
fi
