# [M] Migrate production interpreter and stdlib modules off Rust dialect

## Goal

Remove `#![dialect(Rust)]` from the 5 non-`lang/rust` production modules in `rattle/compiler/` and `rattle/library/`—`rattle/compiler/interpreter/src/language/operators.rt`, `rattle/compiler/interpreter/src/language/floats.rt`, `rattle/library/std/src/net.rt` (and its inheriting submodules under `std::net`), `rattle/library/std/src/sync/barrier.rt`, and `rattle/library/third_party/rust/std/src/os/unix/net.rt` (and `address.rt`)—so zero production compiler or standard-library code outside `lang/rust/` relies on the Rust dialect, closing the `THREAT_MODEL_DETAILS.md` interpreter NaN caveat.

Non-goals: removing the `#![dialect(Rust)]` language feature itself, deleting `rattle/library/{core,std}/src/lang/rust*`, or rewriting the ~700 `#![dialect(Rust)]` and ~380 `.rs` test/example/tool/harness files across `rattle/bazel/harness/{plain,with_io}.rt`, `rattle/compiler/test-harness/`, `rattle/tests/`, `rattle/examples/`, and `rattle/tools/`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ narrow dialect cleanup to migrating the 5 production interpreter/stdlib modules off `#![dialect(Rust)]` and drop full Rust-dialect deletion (`delete-rust-dialect.md`), since ~700 `#![dialect(Rust)]` files and ~380 `.rs` files across `bazel/harness/{plain,with_io}.rt`, `examples/`, `tools/`, and unit tests use `#![dialect(Rust)]` as test/example boilerplate (`[XL]` churn for low ROI) while migrating the 5 production modules eliminates real interpreter/stdlib dialect exposure (rejected: rewriting ~1,000 test/example/harness files for full dialect deletion; dropping dialect cleanup altogether).

- **Migrate the 2 interpreter modules to native `.rt`:**
  - [`/rattle/compiler/interpreter/src/language/operators.rt`](/rattle/compiler/interpreter/src/language/operators.rt) and [`/rattle/compiler/interpreter/src/language/floats.rt`](/rattle/compiler/interpreter/src/language/floats.rt): drop `#![dialect(Rust)]` and `use std::lang::rust::native::...`, replace dialect-implicit float/integer operations with native `.rt` arithmetic (using `std::num::MaybeNan<f64>` per [`/rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L411) where NaNs are valid results rather than adding no-NaN preconditions), update `compiler/interpreter/proofs/`, and remove the corresponding dialect caveat from [`/rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
- **Migrate the 3 `std` modules (and their inheriting submodules) to native `.rt`:**
  - [`/rattle/library/std/src/sync/barrier.rt`](/rattle/library/std/src/sync/barrier.rt): drop `#![dialect(Rust)]` and use explicit wrapping/checked native arithmetic while preserving `Barrier`'s public API and `#[never_panics]`/`panics_only_if { ⊥ }` contracts.
  - [`/rattle/library/std/src/net.rt`](/rattle/library/std/src/net.rt): drop `#![dialect(Rust)]` and `use core::lang::rust::native::...`, migrate any inheriting child modules (`dns`, `encoding`, `ip`, `lookup`, `socket_addr`, `tcp`, `udp`) that relied on the parent's `#![dialect(Rust)]`, and remove the now-redundant `#![dialect(Rattle)]` opt-outs from the 7 child modules under `std/src/net/` (`ipv4`, `ipv6`, `parse`, `show`, `socket`, `unaligned`, `dns/message`).
  - [`/rattle/library/third_party/rust/std/src/os/unix/net.rt`](/rattle/library/third_party/rust/std/src/os/unix/net.rt) (and child `address.rt`): drop `#![dialect(Rust)]` and keep `UnixStream`/`UnixListener`/`UnixDatagram` public APIs and proofs intact.
- **Verification:**
  - Confirm `rg -n '^\s*#!\[dialect\(Rust\)\]' rattle/compiler rattle/library --glob '!**/tests/**' --glob '!**/lang/rust/**' --glob '!**/test-harness/**'` returns zero hits (leaving `lang/rust*`, `test-harness`, and `#![dialect(Rattle)]` / dialect-feature tests intact per Non-goals).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`reference-check`, `rattle-proofs`) plus `bazel test //library/std/... //compiler/interpreter/...` and confirm `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling frontend/contract soundness cleanup
- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - open PR `#33` also touches `std::net`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `compiler/interpreter`, `//compiler:proved`, and `//compiler:verdicts`
