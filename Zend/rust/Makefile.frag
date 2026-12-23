# Bindings to the C headers. $(COMMON_FLAGS) makes sure that they are interpreted
# exactly like they are when compiling C. The dependency file takes care of
# regenerating the bindings when any of the headers changes.
-include $(builddir)/bindings.dep
$(builddir)/bindings.rs: $(srcdir)/bindings.h $(srcdir)/bindgen.args
	set -f; $(BINDGEN) $(srcdir)/bindings.h `cat $(srcdir)/bindgen.args` \
		--depfile $(builddir)/bindings.dep -o $@ \
		-- $(COMMON_FLAGS) $(EXTRA_CFLAGS) -DZEND_ENABLE_STATIC_TSRMLS_CACHE=1
