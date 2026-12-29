# [S] Eliminate redundant Cargo/AnTT builds in quest.toml and share build/rattle across worktrees

## Goal

Cut per-PR CPU, RAM, and wall-clock waste in [`quest.toml`](/quest.toml) by eliminating 2–4 redundant throwaway fat-LTO `antt` builds, fixing `ANTT_CACHE_DIR` thrashing and shared `rattle/build/cargo` lock races, narrowing overly broad `rattle-proofs` path triggers, unifying `rattle-proofs`'s double Bazel invocation, and adding an opt-in, input-complete content-addressed `RATTLE_COMPILER_CACHE` so fresh worktrees on trusted single-user hosts that do not edit compiler/AnTT/facade/image/logic sources can reuse a `stage4 == stage5` verified `build/rattle` instead of manually seeding or running a 45-minute bootstrap.

Non-goals: replacing the 5-stage byte-identical `stage4 == stage5` bootstrap for compiler/AnTT/logic landing gates (fast 2-stage dev rebuilds are tracked in [`/quest/m2/spike-decouple-antt-and-fast-bootstrap.md`](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md)), weakening `AGENTS.md` proving gates, removing `.githooks/pre-push`, or disabling `overflow-checks = true` / `antt-appendvec` debug assertions.

## Plan

- **Eliminate duplicate throwaway fat-LTO Cargo compiles and `ANTT_CACHE_DIR` thrashing ([`quest.toml`](/quest.toml#L29-L45), [`quest.toml`](/quest.toml#L108-L122), [`quest.toml`](/quest.toml#L156-L171)):**
  - In `antt-tests` ([`quest.toml`](/quest.toml#L29-L45)): export `RUSTFLAGS='-C link-arg=-Wl,--build-id=sha1'` uniformly across all `cargo test` and `cargo build` commands (eliminating line 38's mid-script `RUSTFLAGS` toggle that currently forces two full single-threaded fat-LTO workspace compiles from scratch), pass `--config profile.release.lto=false --config profile.release.codegen-units=16` (preserving `overflow-checks = true` and `antt-appendvec` debug assertions per `AGENTS.md`), reuse a persistent Cargo target dir instead of deleting `mktemp -d` on exit, and set an isolated `ANTT_CACHE_DIR="$work/antt-cache"` (or build-id-scoped cache) so ephemeral `antt` binaries neither disable caching nor thrash shared `~/.cache/antt` across concurrent agents ([`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L156), [`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L5459)).
  - In `reference-check` ([`quest.toml`](/quest.toml#L108-L122)): reuse the same persistent non-LTO release `antt` target dir with `RUSTFLAGS='-C link-arg=-Wl,--build-id=sha1'` and an isolated `ANTT_CACHE_DIR` instead of building a 3rd ephemeral fat-LTO `antt` binary from scratch.
  - In `rattle-proofs` ([`quest.toml`](/quest.toml#L156-L171)): pass `--config profile.release.lto=false --config profile.release.codegen-units=16` to `build_antt` inside `flock rattle/build/quest-logic-hashes.lock` (matching [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L31)), since `rattle-proofs` only runs `antt --version` and one `antt nf` call on `Print.antt`.
  - In [`rattle/bootstrap/check-static.sh`](/rattle/bootstrap/check-static.sh) / [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh): isolate `CARGO_TARGET_DIR` (or guard `rattle/build/cargo` with `flock`) so `bootstrap-static` (`quest.toml:65`) cannot race with `rattle-proofs`'s `build_antt` on `rattle/build/cargo`.
- **Narrow `rattle-proofs` path triggers and unify its Bazel invocation ([`quest.toml`](/quest.toml#L129-L142), [`quest.toml`](/quest.toml#L190-L191)):**
  - Exclude documentation files (`**/*.md`) and non-AnTT `x86-model` subtrees (`x86-model/x86/lean/**`, `x86-model/x86-user/lean/**`, `x86-model/x86-run/**`, `x86-model/x86-demo/**`, `x86-model/x86-examples/**`) from `rattle-proofs`'s `paths` while keeping `x86-model/x86/antt/**` and `x86-model/x86-user/antt/**` (the actual inputs to `model.lock`) covered, so docs-only and Lean-only edits never trigger multi-hour proof gates.
  - Merge `bazel build //library/{core,os,access,heap,global,alloc,std}` and `bazel test //compiler:proved //compiler:verdicts` ([`quest.toml`](/quest.toml#L190-L191)) into one `bazel` invocation (coordinating with [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)'s `--batch` flag) so Skyframe loading/analysis runs once; evaluate proving stdlib via `theorem_test` targets if it avoids unused `-O3` stdlib codegen ([`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L116-L120), [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L203-L204)) while keeping every stdlib proof obligation gated.
  - Evaluate enabling `cache = true` on `quest.toml` tasks whose inputs are fully captured by `paths`, documenting any task that must stay `cache = false`.
- **Opt-in, input-complete `build/rattle` cache across worktrees ([`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L60), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L78-L84), [`quest.toml`](/quest.toml#L146-L188)):**
  - Keep cross-worktree seeding **strictly opt-in** via `RATTLE_COMPILER_CACHE` (unset by default, preserving the exact current `rattle-proofs` trust boundary unless explicitly enabled on a trusted single-user host).
  - Close the input-coverage gap before caching: `hash_compiler` only hashes `*.rt` files ([`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L78-L84)) and `ANTT_SOURCE_STAMP` only covers `antt-elab` and its path-dependency closure ([`antt/crates/antt-elab/build.rs`](/antt/crates/antt-elab/build.rs)), omitting direct image dependencies (`antt-meter`, `antt-native`, `antt-process-sys` in [`rattle/bootstrap/image/Cargo.toml`](/rattle/bootstrap/image/Cargo.toml#L22-L24)), `rattle/compiler/antt-facade/**`, `rattle/bootstrap/image/**` (`Cargo.toml`, `*.rs`, `allocator/**`, `memory/**`, `antt.profdata.gz`), `rattle/bootstrap/for-musl.sh`, `rattle/bazel/rust.bzl`, `rattle/compiler/cli/rattle/profile.txt`, and `rattle/compiler/backend/abi/tables/{assembly,listings}/**`. Add a deterministic `hash_image` helper in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh) hashing all of `antt/crates/**`, `antt/kernels/**`, `antt/Cargo.*`, `antt/rust-toolchain.toml`, `rattle/compiler/antt-facade/**`, `rattle/bootstrap/image/**`, `rattle/bootstrap/for-musl.sh`, `rattle/bazel/rust.bzl`, `rattle/compiler/cli/rattle/profile.txt`, and `rattle/compiler/backend/abi/tables/{assembly,listings}/**` (so the key cannot fall behind `image/Cargo.toml`), and include `expected_image_sha256` in the 4-part cache key (`<expected_antt>-<expected_compiler>-<expected_logic_sha256>-<expected_image_sha256>`).
  - Populate `$RATTLE_COMPILER_CACHE/<key>/rattle` + `<key>/rattle.sha256` **only** from [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L60) after `diff --recursive --brief build/stage4 build/stage5` succeeds (via write-to-temp + atomic rename), never from an unverified local binary in `rattle-proofs`.
  - In `quest.toml`'s `rattle-proofs`, when `RATTLE_COMPILER_CACHE` is set and `rattle/build/rattle` is absent, compute all four expected hashes (`expected_antt`, `expected_compiler`, `expected_logic_sha256`, `expected_image_sha256`), verify the cached binary against its sidecar `rattle.sha256` (protecting against partial/corrupt files, not hostile cache tampering), copy it to `rattle/build/rattle`, and still run the full `stamp.rti` + `strings` verification checks.
  - Document `RATTLE_COMPILER_CACHE` and its single-user trust assumption (matching [`README.md`](/README.md#L79)) in [`rattle/README.md`](/rattle/README.md).
- **Verification:**
  - Run `quest check`, `antt-tests`, `bootstrap-static` (Linux and macOS), `reference-check`, and `rattle-proofs` on `x86_64-linux`.
  - Report before/after wall time for `antt-tests` and `reference-check`.
  - Verify with `RATTLE_COMPILER_CACHE` set: (1) a fresh worktree with matching compiler/AnTT/facade/image/logic hashes auto-seeds cleanly and passes `rattle-proofs`; (2) editing only a file in `rattle/compiler/antt-facade/src/`, `rattle/bootstrap/image/`, or `antt/crates/antt-process-sys/src/` (or `antt-meter`/`antt-native`) misses the cache and fails loudly with the missing-compiler error instead of seeding `main`'s binary; (3) corrupting the cached binary fails the sidecar `rattle.sha256` check before seeding; and (4) with `RATTLE_COMPILER_CACHE` unset, default behavior is unchanged.
  - Confirm a `.md`-only edit under `rattle/bootstrap/README.md` or a Lean-only edit under `x86-model/x86/lean/` no longer triggers `rattle-proofs`.

## Waiting

- Maintainer: Should `rattle-proofs` accept an opt-in `RATTLE_COMPILER_CACHE` populated by another worktree's `bootstrap.sh` on the same host?
  - Opt-in via `RATTLE_COMPILER_CACHE` (Recommended) - default `rattle-proofs` behavior and trust boundary stay unchanged unless explicitly opted in on a trusted single-user host, with a 4-part input-complete key (`antt` + `compiler` + `logic` + `image`), sidecar `.sha256` corruption check, and `stage4 == stage5` population only
  - Seed only from `main` or a published release - restricts cached compilers to merged `main` builds
  - Development only, never in `rattle-proofs` - keeps the merge gate strictly on worktree-local `build/rattle`
  - Drop compiler caching from this quest - keep only the `quest.toml` Cargo/AnTT/path fixes

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also modifies `quest.toml` and `rattle/bootstrap/build-static.sh`; coordinate/rebase cleanly
- [Bound Bazel output base footprint and avoid custom /tmp output roots](/quest/m1/bound-bazel-output-footprint.md) - sibling Bazel disk-footprint quest (`#60`)
- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) - complementary `m2` spike for fast dev rebuilds when compiler/AnTT sources change

## Hosts

- linux
- x86_64 - verifies `rattle-proofs`, `reference-check`, `antt-tests`, and cross-worktree `build/rattle` seeding
- macos - verifies `bootstrap-static` (`check-static.sh` / `build-static.sh`) portability
