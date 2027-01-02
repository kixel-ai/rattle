# [M] Cut over rattle/compiler/antt and bootstrap to native-Rattle AnTT, deleting antt-facade and bootstrap/image

## Goal

Wire `rattle/compiler/antt` directly to the proved in-tree native-Rattle AnTT crates (`antt-kernel`, `antt-session`, `antt-cache`, `antt-diagnostics`, `antt-terms`, `antt-text`) with **zero FFI**, making `rattle` a pure, zero-axiom standalone native Rattle binary — deleting [`rattle/compiler/antt-facade/`](/rattle/compiler/antt-facade/) (`53` `.rs` files, ~9.6k non-test LOC), [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) (all 127 `extern "Rust"` calls & `AnttMayPanic`), [`rattle/bootstrap/image/`](/rattle/bootstrap/image/Cargo.toml) (`5` `Cargo.toml` manifests, `8` `.rs` files, `antt.profdata.gz`, `train.sh`), [`rattle/third_party/llvm-libc/bootstrap/image/memory.rs`](/rattle/third_party/llvm-libc/bootstrap/image/memory.rs) (`1` `.rs` file), and [`rattle/bootstrap/{for-musl.sh,build-static.sh,check-static.sh}`](/rattle/bootstrap/), while switching `bootstrap.sh`, `bootstrap-dev.sh`, `export-compiler-mir.sh`, and `rattle/BUILD.bazel` (`//:built_antt` prebuilt `genrule`, zero Bazel cycle) to build pure native-Rattle `rattle`, `antt`, and `antt-core` with a non-circular Stage-0 root and byte-identical 5-stage `stage4 == stage5` verification.

Non-goals: deleting the compiler's `extern "Rust"` language feature or `rattle/tests/ffi/rust/` (owned by [`/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md`](/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md)), or purging the `antt/` Cargo workspace / `@rules_rust` / `flake.nix` `rust-overlay` (owned by [`/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md`](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; fixed non-circular Stage-0 root, prebuilt `genrule` Bazel wiring, `AGENTS.md`/`VISION.md` updates, and PR `#232` Phase-4 `## Waiting` after PR `#247` round-1 review): ✅ eliminate the entire Rust↔Rattle FFI bridge (`antt-facade`, `facade.rt`, `Packer`/replay, `rattle/bootstrap/image`, `--image`, `build-static.sh`) in one atomic bootstrap-migration quest once native-Rattle `antt-cli` passes full parity and PR `#232` Phase 4's kernel soundness proof lands, keeping Stage 0 non-circular and updating `AGENTS.md`/`VISION.md`/`rattle/README.md`/`rattle/bootstrap/README.md` in the same PR (rejected: circular Stage-0 building native `antt` with a compiler that does not exist yet; making `//compiler/antt-cli:antt` the direct `//bazel:antt` default and creating a Bazel cycle; deleting `build-static.sh`/`check-static.sh` while leaving `AGENTS.md` requiring them).

- **1. Replace `rattle/compiler/antt/src/facade.rt` with direct native-Rattle AnTT calls:**
  - Replace the 127 `extern "Rust"` bindings in `rattle/compiler/antt/src/` (and `AnttMayPanic` in `specs/Panics.antt`) with direct Rattle calls into `//compiler/antt-session`, `//compiler/antt-cache`, `//compiler/antt-kernel`, `//compiler/antt-terms`, and `//compiler/antt-diagnostics` (eliminating `Packer`/replay handle serialization and removing `rust_deps = ["//compiler/antt-facade"]` from [`rattle/compiler/antt/BUILD.bazel`](/rattle/compiler/antt/BUILD.bazel)).
  - Remove `--axiom antt` / Rust-facade foreign axioms from `//compiler:verdicts` and `rattle/compiler/cli/rattle/BUILD.bazel` so `rattle` itself gets a zero-axiom proved verdict (`//compiler:proved`, `//compiler:verdicts`).
- **2. Switch `bootstrap.sh`, `bootstrap-dev.sh`, `export-compiler-mir.sh`, `nightly.yml`, compiler hashes, and Bazel `//:built_antt` off Rust `image`:**
  - Update [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh), [`rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`rattle/bootstrap-dev.sh`](/rattle/bootstrap-dev.sh), [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh), and [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml) to link `rattle` directly as a pure Rattle binary (`link` without `--image`), build native-Rattle `build/antt` and `build/antt-core` alongside `build/rattle`, and update `find_verified_seed_in_cache` / `publish_compiler_cache` / `check_rattle_stamps` / `--version` cache-key parsing for the native whole-executable stamp.
  - **Uniform seed signature & non-circular Stage-0 root:** Keep a single uniform seeded signature `./bootstrap.sh <seed-rattle>` (where `build/antt` sits alongside `rattle` in the same verified cache entry directory, or `rattle` invokes its sibling `antt` binary, keeping `nightly.yml`'s `bootstrap.sh "$seed"` call unchanged). For an unseeded from-scratch source audit (`./bootstrap.sh --from-scratch`), Stage 0 checks out a pinned pre-cutover `antt` commit into a scratch directory and builds it from source using that pinned commit's own `flake.nix` (`nix develop`, no downloaded seed binary) solely to run `rattle/reference` Stage 1, then immediately builds native-Rattle `rattle`, `antt`, and `antt-core` in Stage 2 and runs Stages 2–5 with zero Rust.
  - **Include embedded `antt/builtin/**` in compiler hashes after `hash_image` retires:** add every embedded `.antt`/`.core.antt` file under `antt/builtin/**` (`prelude/`, `core/`, `native/`) to `hash_compiler` and `hash_compiler_only` in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh) and to the sources of `antt_hash` in [`rattle/compiler/cli/BUILD.bazel`](/rattle/compiler/cli/BUILD.bazel), verifying mechanically that editing `antt/builtin/prelude/Axiom.antt` changes `hash_compiler`, `header.rt`'s compiler stamp, and the compiler cache key.
  - **Cycle-free Bazel `//bazel:antt` default:** Point `//bazel:antt`'s default at the prebuilt `genrule` (`//:built_antt` copying `build/antt`, matching `//:bootstrapped` -> `build/rattle`) — never directly at `//compiler/antt-cli:antt`, avoiding the `//bazel:antt -> //compiler/antt-cli:antt -> //bazel:checked_logic -> //bazel:antt` cycle.
  - Update [`rattle/bootstrap/export-compiler-mir.sh`](/rattle/bootstrap/export-compiler-mir.sh) to export pure Rattle MIR for `rattle`, `antt`, and `antt-core` with zero `antt.shims` (coordinating with [`kixel-ai/snek#943`](https://github.com/kixel-ai/snek/issues/943) and [`kixel-ai/snek#944`](https://github.com/kixel-ai/snek/issues/944) for off-x86-64 `mir2llvm` builds).
- **3. Delete `antt-facade`, `bootstrap/image`, and static Rust bootstrap scripts, and update docs/rules:**
  - Delete `rattle/compiler/antt-facade/`, `rattle/bootstrap/image/`, `rattle/third_party/llvm-libc/bootstrap/image/memory.rs`, `rattle/bootstrap/{for-musl.sh,build-static.sh,check-static.sh}`, and replace `[tests.bootstrap-static]` in [`quest.toml`](/quest.toml) with a pure-MIR export + native-`antt` smoke check.
  - Document the exact seeded and `--from-scratch` Stage-0 root in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) and [`rattle/README.md`](/rattle/README.md), and update [`AGENTS.md`](/AGENTS.md), [`VISION.md`](/VISION.md), and [`quest/README.md`](/quest/README.md) (getting maintainer agreement for `AGENTS.md`/`VISION.md` edits per `quest context`) to remove references to the deleted `build-static.sh` / `check-static.sh` scripts.
- **4. Verification & 5-stage bootstrap:**
  - Run a pre-change seeded 5-stage `cd rattle && ./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux` (plus clean `export-compiler-mir.sh` smoke).
  - Prove `//library/*`, `//compiler:proved`, `//compiler:verdicts` (with zero foreign axioms!), `//compiler:runs`, and pass `quest test --tier gate`.

## Waiting

- kixel-ai/rattle: PR `#232` lands Phase 4 of the native-Rattle proof kernel (`proved-native-rattle-antt-kernel-soundness-and-ffi.md`), then wire it into `## Required` (check with `gh pr view -R kixel-ai/rattle 232 --json state`)

## Required

- [Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate](/quest/m4/zero-rust/native-antt-cli-and-parity.md) - confirms full native-Rattle `antt` parity and performance before cutover
- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m4/proved-native-rattle-antt-kernel.md) - Phase 1 kernel foundation (plus PR `#232` Phase 4 via `## Waiting`)

## Related

- [Build static AnTT library with PGO profile](/quest/m3/static-antt-pgo.md) - superseded/dropped once `build-static.sh` is deleted here (already dropped in queued PR `#232`)
- [Delete extern "Rust", rattle shims, rust_deps, and tests/ffi/rust](/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md) - unblocked once `rattle/compiler/antt` drops `facade.rt` and `snek` clears its callers
- [Purge remaining Rust antt workspace, rules_rust, rust-overlay, and add zero-Rust gate](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md) - final deletion of all remaining Rust

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage `stage4 == stage5` bootstrap and full `quest test --tier gate`
