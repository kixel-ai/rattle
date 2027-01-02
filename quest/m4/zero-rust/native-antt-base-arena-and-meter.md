# [M] Build native-Rattle antt-base: safe doubling-slab arena, bytes/SHA-256, BigNat, JSON, and memory meter

## Goal

Implement the foundational zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-base/` replacing six Rust utility/OS crates — [`antt-appendvec`](/antt/crates/antt-appendvec/Cargo.toml), [`antt-bytes`](/antt/crates/antt-bytes/Cargo.toml), [`antt-native`](/antt/crates/antt-native/Cargo.toml), [`antt-meter`](/antt/crates/antt-meter/Cargo.toml), [`antt-process-sys`](/antt/crates/antt-process-sys/Cargo.toml), and `antt/third_party/{sha2,xz}` (`29` `.rs` files, ~6.7k non-test LOC) plus `num-bigint` and `serde_json` — using Rattle-native safe abstractions (power-of-two doubling slab arena on `library/heap`, `core::simd::sha256`, proved `BigNat`, minimal proved JSON codec, and explicit `Result<T, LimitError>`), wire `antt/builtin/**` into every freshness hash, Bazel repo rule, and CI gate, and relocate `antt/crates/antt-native/modules/**/*.antt` to `antt/builtin/native/`.

Non-goals: porting `antt-appendvec`'s `unsafe` `PROT_NONE`/`mprotect`/`madvise` mmap tricks (replaced by a 100% safe power-of-two doubling slab arena), porting `antt-process-sys::exit_where_memory_ran_out`'s `SIGABRT`+`errno` hack (`library/heap` fails cleanly), or porting ELF `--build-id` / Darwin `LC_UUID` readers (replaced by whole-executable SHA-256 digests).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; wired `antt/builtin/**` into all freshness stamps and gates after PR `#247` round-2 review): ✅ unify the six Rust foundation crates into one proved, zero-`unsafe` native-Rattle crate (`rattle/compiler/antt-base/`) built on `library/heap`, `core::simd::sha256`, power-of-two doubling slabs reaching >= `2^29` nodes, and `Result<T, LimitError>`, adding `antt/builtin/**` to every freshness hash and gate in the exact same PR that creates `antt/builtin/` (rejected: moving embedded `.antt` sources outside `antt/crates/**` without adding `antt/builtin/**` to `hash_image`, `hash_antt_dev_inputs`, `commit_diff_changes_compiler`, `rattle-proofs.sh`, `quest.toml`, `nightly.yml`, and `@antt_src`).

- **1. Wire `antt/builtin/**` into every freshness stamp, Bazel glob, and gate before relocating files:**
  - Add `antt/builtin/**` alongside `antt/crates/**` in:
    - [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh): `hash_image`, `hash_antt_dev_inputs`, `hash_antt` (the AnTT stamp that `check_compiler.sh` compares since `#131`), and `commit_diff_changes_compiler`.
    - The two other copies of that stamp, which have to agree with `hash_antt`: `ANTT_TREE_HASH` in [`antt/crates/antt-cli/build.rs`](/antt/crates/antt-cli/build.rs), and the `source_files` glob in [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel).
    - [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (`:107`).
    - [`quest.toml`](/quest.toml): `[tests.antt-tests]`, `[tests.bootstrap-static]`, `[tests.reference-check]`, and `[tests.rattle-proofs]` (also add `antt/tests/**` to `[tests.antt-tests]` and `[tests.rattle-proofs]` so golden fixtures relocated to `antt/tests/fixtures/**` by later quests continue selecting both gates).
    - [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml) path filters.
    - [`rattle/bazel/antt_src.bzl`](/rattle/bazel/antt_src.bzl) (symlink `builtin/` into `@antt_src`) and [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel) (`compile_data` globs for `antt-native`).
  - Relocate `antt/crates/antt-native/modules/**/*.antt` to `antt/builtin/native/`, update Rust `antt-native`'s `include_str!` paths and `antt/crates/antt-elab/build.rs` (if it hashes native modules), and establish the standard Rattle embedding mechanism for `antt/builtin/**` (since Rattle's `include_str!` enforces `within` in [`rattle/compiler/driver/src/modules/paths.rt`](/rattle/compiler/driver/src/modules/paths.rt) requiring paths inside the crate root: either a small generated source crate built by Bazel/`steps.sh` or in-crate `src/` symlinks verified under both Bazel and `bootstrap.sh`, reused identically by `antt-core` and `antt-elab-lowering`). Verify mechanically that touching a file under `antt/builtin/native/` changes `hash_image`, `hash_antt_dev_inputs`, and the AnTT stamp in all three places (`build/antt.hash`, `antt --version`, and Bazel's `antt_hash`), and triggers `antt-tests`, `bootstrap-static`, and `rattle-proofs`.
- **2. Safe power-of-two doubling slab arena (`arena.rt`, replacing `antt-appendvec`):**
  - Implement `AppendArena<T>` as a fixed-size directory of 24–28 **power-of-two doubling slabs** (starting e.g. at 64 KiB / 4,096 entries and doubling per slot so 20–24 slots exceed Rust's default `2^29`-node / ~10 GiB arena capacity with O(1) leading-zeros bitshift indexing) allocated from `library/heap`, with a single-writer handle and lock-free concurrent readers synchronized via Acquire/Release `AtomicUsize` published length (`Result<Idx, LimitError>` on cap/OOM, zero `unsafe`).
  - Benchmark single-thread append + multi-thread concurrent read throughput and RSS vs Rust `antt-appendvec`, and record the measured Rust-to-Rattle LOC ratio and proving RAM/time to calibrate Waves 1–3.
- **3. Bytes, wire primitives, names, and SHA-256 (`bytes.rt`, `hash.rt`, `names.rt`, replacing `antt-bytes` + `third_party/{sha2,xz}`):**
  - Implement `Span`, name/segment encoding & parsing, deterministic content checksums, and SHA-256 hashing backed directly by Rattle's proved [`core::simd::sha256`](/rattle/library/core/src/simd/sha256.rt) (zero `unsafe`, zero `sha_ni.rs`).
- **4. Native extensions (`bignat.rt`, `native.rt`, replacing `antt-native` + `num-bigint`):**
  - Implement proved arbitrary-precision unsigned integers (`BigNat` over `Vec<u64>` limbs: add, sub, mul, div/rem, gcd, shifts, decimal/binary wire codec, explicit byte/limb cap returning `LimitError`), plus native `Char` and `String` extension operations matching [`antt/docs/native-extensions.md`](/antt/docs/native-extensions.md).
  - Run differential property tests against Rust `antt-native` / `num-bigint` across edge limbs (0, 1, `2^64-1`, carry chains, large division/gcd).
- **5. Minimal proved JSON codec (`json.rt`, replacing `serde_json`):**
  - Implement a bounded-depth, `#[never_panics]` JSON parser and serializer covering `antt-project.json`, `antt report`, `antt info --json`, `antt tokens`, and `antt lsp` with strict UTF-8 / escape validation.
- **6. Process memory meter & limits (`meter.rt`, replacing `antt-meter` + `antt-process-sys`):**
  - Implement `LimitError` (step, memory, arena-node, stack-depth, OOM) and the Linux process-memory watcher reading `/proc/self/status` (`VmRSS`), `/proc/meminfo`, and `/sys/fs/cgroup` via `std::fs` + `std::os::linux::exit_group` (with an explicit platform hook for Darwin memory telemetry from [`/quest/m4/process-liveness-and-darwin-memory.md`](/quest/m4/process-liveness-and-darwin-memory.md), lowered by [`kixel-ai/snek#944`](https://github.com/kixel-ai/snek/issues/944)).
- **7. Verification:**
  - Prove `//compiler/antt-base/...` via `bazel test` with `0 unproved` modules, `0` new axioms, `#[never_panics]` on core codecs/arena/BigNat, differential parity tests against Rust `antt-bytes`/`antt-native`, verify `antt/builtin/native/` stamp/gate sensitivity, and pass `quest test --tier pr`.

## Related

- [Add a process liveness check and Darwin memory figures to std](/quest/m4/process-liveness-and-darwin-memory.md) - gives the meter its figures on macOS
- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m4/proved-native-rattle-antt-kernel.md) - sibling foundation; keep wire/span/limit primitives aligned with `antt-kernel`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-base/...` and runs differential tests against Rust `antt-bytes`/`antt-native`
