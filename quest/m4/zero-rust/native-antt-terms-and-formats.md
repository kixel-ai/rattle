# [M] Build native-Rattle antt-terms and antt-formats: unified session arena, whole-binary cache stamp, and .oantt layouts

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-terms/` replacing [`antt-terms`](/antt/crates/antt-terms/Cargo.toml) (`44` `.rs` files, ~17.9k non-test LOC), [`antt-formats`](/antt/crates/antt-formats/Cargo.toml) (`8` `.rs` files, ~3.8k non-test LOC), and `antt/third_party/{cctt,pytudes}` (`2` `.rs` files) — unifying session term storage, definition/global tables, interval/cofibration ops, and binary `.oantt` / `.antt-interface` formats directly over `rattle/compiler/antt-kernel` and `rattle/compiler/antt-base`, with a fail-closed **whole-executable SHA-256 + embedded-prelude digest** cache stamp replacing ELF `--build-id` and Darwin `LC_UUID`.

Non-goals: duplicating `antt-kernel`'s binary wire format or universe/cofibration normalizer (reuse `rattle/compiler/antt-kernel` directly), or implementing the `.core.antt` text parser/printer (owned by [`/quest/m4/zero-rust/native-antt-core-text.md`](/quest/m4/zero-rust/native-antt-core-text.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; upgraded cache stamp from `*.rt`-only source hash to whole-executable SHA-256 + embedded-prelude digest after PR `#247` round-1 review): ✅ merge `antt-terms` and `antt-formats` into one clean Wave-1 native-Rattle layer atop `antt-base` and `antt-kernel` Phase 1, computing cache identity from the whole running executable image bytes plus embedded prelude/flag digests so compiler fixes, prelude edits, and host-code changes can never reuse stale `.oantt` verdicts (rejected: hashing only `*.rt` files, which misses compiler rebuilds, embedded `.antt` preludes, and host code per `antt/docs/packaging.md`; keeping ELF/Mach-O `LC_UUID` scraping).

- **1. Unified session term arena & globals table (`terms.rt`, `globals.rt`, `interval.rt`, `sexp.rt`):**
  - Build the session term arena directly on `antt-base`'s safe doubling-slab `AppendArena` and `antt-kernel`'s term/level/cofibration types so there is zero translation loss between session terms and kernel wire streams.
  - Implement global declaration tables, dependency-cycle refusal for promised bodies, built-in `Prim` registry, interval/cofibration helpers (replacing `third_party/cctt/.../interval.rs`), and s-expression debug printers (replacing `third_party/pytudes/.../sexp.rs`).
- **2. Fail-closed `.oantt` checked-module and `.antt-interface` binary formats (`formats.rt`, `cache_stamp.rt`):**
  - Port `antt-formats` checked-module, interface, and record-pack binary codecs (preserving all security/deserialization invariants from `m2/antt-deserialization-and-security-hardening.md` and native zstd/compression support if landed via `m2/compress-proof-interfaces-and-no-cache.md`).
  - Compute the cache identity stamp once at startup by hashing **the whole running executable's bytes** (`/proc/self/exe` on Linux via `core::simd::sha256`; hosted executable digest on Darwin tracked in [`kixel-ai/snek#944`](https://github.com/kixel-ai/snek/issues/944)) combined with a compile-time digest of all embedded `.antt`/`.core.antt` preludes and build options (failing closed if the executable cannot be hashed), and write cache artifacts atomically via temp-file + rename.
- **3. Differential conformance:**
  - Verify round-trip serialization, content-hash parity, stale-stamp refusal on binary/prelude changes, and negative/truncated/corrupt `.oantt` rejection against Rust `antt-terms` and `antt-formats` across `antt/lib`, `antt/port`, and `rattle/logic` cache directories.
- **4. Verification:**
  - Prove `//compiler/antt-terms/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`), pass differential format/hash tests, and keep `quest test --tier pr` green.

## Required

- [Build native-Rattle antt-base: safe doubling-slab arena, bytes/SHA-256, BigNat, JSON, and memory meter](/quest/m4/zero-rust/native-antt-base-arena-and-meter.md) - provides `AppendArena`, SHA-256, `BigNat`, and `LimitError`
- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m4/proved-native-rattle-antt-kernel.md) - provides canonical core wire, term, level, and cofibration types shared with the kernel

## Related

- [Build native-Rattle antt-core-text: .core.antt parser/printer, kernel door, and digests](/quest/m4/zero-rust/native-antt-core-text.md) - consumes `antt-terms` and `.oantt` formats
- [Build native-Rattle antt-values: NbE evaluator with blanks, conversion, and wire emission](/quest/m4/zero-rust/native-antt-values.md) - shares core term/level types

## Hosts

- linux
- x86_64 - proves `//compiler/antt-terms/...` and runs differential format/hash checks
