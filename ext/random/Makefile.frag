$(builddir)/php_random_rust.lo: $(srcdir)/*.rs $(srcdir)/Cargo.toml $(srcdir)/Cargo.lock \
		$(top_srcdir)/Zend/rust/src/*.rs $(top_srcdir)/Zend/rust/Cargo.toml \
		$(top_srcdir)/Zend/rust/link.sh Zend/rust/bindings.rs
	RUSTC="$(RUSTC)" RUSTFLAGS="$(PHP_RUSTFLAGS) $$RUSTFLAGS" \
	PHP_RUST_BINDINGS="`pwd`/Zend/rust/bindings.rs" \
		$(CARGO) build --offline --locked $(PHP_CARGO_FLAGS) \
			--manifest-path $(srcdir)/Cargo.toml \
			--target-dir $(builddir)/target
	CC="$(CC)" OBJCOPY="$(OBJCOPY)" $(SHELL) $(top_srcdir)/Zend/rust/link.sh \
		$(builddir)/target/$(PHP_CARGO_PROFILE)/libphp_random.a php_random $@
