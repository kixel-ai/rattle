# Standalone distribution and low-priority collection rewrites

## Goal

Publish self-contained, pre-compiled per-architecture GitHub Releases on `kixel-ai/rattle` ([`#8`](https://github.com/kixel-ai/rattle/issues/8)) reusing `rattle2`/`snek`'s stabilized multi-arch pipeline (`snek-v0.3.0+`) without gating higher-leverage TCB burn-down (`m3`) or additive stdlib/FFI work (`m4`), and house low-priority allocator-generic collection rewrites (`HashMap`, `HashSet`, `BTreeMap`, `BTreeSet`, `String<A>`, single-alloc `RawMap`) cleanly behind core vision bets.
