# Everything that is generated is stored in $(builddir)/build. The rules for the individual
# extensions are added by PHP_ADD_RUST_CRATE().

# $(COMMON_FLAGS) makes sure that the headers are interpreted exactly like they are when
# compiling C.
PHP_BINDGEN = BINDGEN="$(BINDGEN)" $(SHELL) $(srcdir)/bindgen.sh
PHP_BINDGEN_CFLAGS = $(COMMON_FLAGS) $(EXTRA_CFLAGS) -DZEND_ENABLE_STATIC_TSRMLS_CACHE=1
PHP_RUST_LINK = CC="$(CC)" OBJCOPY="$(OBJCOPY)" $(SHELL) $(srcdir)/link.sh

# The dependency file takes care of regenerating the bindings when a header changes.
-include $(builddir)/build/bindings/zend.dep
$(builddir)/build/bindings/zend.rs: $(srcdir)/bindings.h $(srcdir)/bindgen.args $(srcdir)/bindgen.sh
	$(PHP_BINDGEN) $(srcdir) $@ $(PHP_BINDGEN_CFLAGS)

# A single call to Cargo builds all of the crates. There is no unwinder, thus this requires
# panic=abort. Extensions outside of php-src do not need to configure it on their own.
$(builddir)/build/crates.stamp: $(srcdir)/src/*.rs $(srcdir)/Cargo.toml \
		$(top_srcdir)/Cargo.toml $(PHP_CARGO_LOCK) $(builddir)/build/bindings/zend.rs
	CARGO_PROFILE_DEV_PANIC=abort CARGO_PROFILE_RELEASE_PANIC=abort \
	RUSTC="$(RUSTC)" RUSTFLAGS="$(PHP_RUSTFLAGS) $$RUSTFLAGS" \
	PHP_RUST_BINDINGS="`pwd`/$(builddir)/build/bindings" \
		$(CARGO) build $(PHP_CARGO_FLAGS) $(PHP_RUST_CRATES) \
			--manifest-path $(top_srcdir)/Cargo.toml \
			--target-dir $(builddir)/build/target
	touch $@

# The crates of all the extensions that are part of the PHP binary.
$(builddir)/build/php_rust.lo: $(builddir)/build/crates.stamp $(srcdir)/link.sh
	$(PHP_RUST_LINK) $@ $(PHP_RUST_STATIC_LIBS)
