#!/bin/sh
#
# Usage: bindgen.sh <directory> <output>.rs <C compiler flag>...
#
# Generate the bindings to the C headers that are included by bindings.h in the given
# directory. The declarations to generate bindings for are listed in bindgen.args.

# The arguments are regular expressions, they must not be expanded by the shell.
set -ef

dir=$1
out=$2
shift 2

mkdir -p "$(dirname "$out")"

# shellcheck disable=SC2046
exec ${BINDGEN:-bindgen} "$dir/bindings.h" \
	--rust-target 1.85 \
	--rust-edition 2024 \
	--use-core \
	--no-layout-tests \
	--no-doc-comments \
	--default-enum-style consts \
	--no-prepend-enum-name \
	--enable-function-attribute-detection \
	$(cat "$dir/bindgen.args") \
	--depfile "${out%.rs}.dep" -o "$out" \
	-- "$@"
