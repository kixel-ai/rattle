# [S] Eliminate redundant Cargo/AnTT builds in quest.toml and share build/rattle across worktrees

## Goal

Cut per-PR CPU, RAM, and wall-clock waste in [`quest.toml`](/quest.toml) by eliminating 2–4 redundant throwaway fat-LTO `antt` builds, fixing `ANTT_CACHE_DIR` thrashing and shared `rattle/build/cargo` lock races, narrowing overly broad `rattle-proofs` path triggers, unifying `rattle-proofs`'s double Bazel invocation, and auto-seeding verified `rattle/build/rattle` binaries from a host-shared content-addressed cache so fresh worktrees that do not edit compiler/AnTT/logic skip manual seeding or 45-minute bootstraps.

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
- **Auto-seed `rattle/build/rattle` from a host-shared content-addressed cache ([`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L60), [`quest.toml`](/quest.toml#L146-L188)):**
  - Store verified `build/rattle` binaries in `${RATTLE_COMPILER_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/rattle/compilers}/<expected_antt>-<expected_compiler>-<expected_logic_sha256>/rattle` via write-to-temp + atomic rename (populated at the end of `bootstrap.sh` after stages 4 == 5 pass, and by `rattle-proofs` after a local `build/rattle` passes all three hash checks).
  - In `quest.toml`'s `rattle-proofs`, compute `(expected_antt, expected_compiler, expected_logic)` first; if `rattle/build/rattle` is absent in a fresh worktree and a matching cached binary exists, copy/hardlink it to `rattle/build/rattle` and still run the full `stamp.rti` + `strings` verification checks so any corrupt or mismatched cache entry fails closed.
  - Document `RATTLE_COMPILER_CACHE` briefly in [`rattle/README.md`](/rattle/README.md).
- **Verification:**
  - Run `quest check`, `antt-tests`, `bootstrap-static` (Linux and macOS), `reference-check`, and `rattle-proofs` on `x86_64-linux`.
  - Report before/after wall time for `antt-tests` and `reference-check`.
  - Verify a fresh worktree with no `rattle/build/rattle` auto-seeds cleanly from `RATTLE_COMPILER_CACHE` when compiler/AnTT/logic hashes match, fails closed on a tampered or mismatched cached binary, and verify a `.md`-only edit under `rattle/bootstrap/README.md` or `x86-model/x86/lean/` no longer triggers `rattle-proofs`.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also modifies `quest.toml` and `rattle/bootstrap/build-static.sh`; coordinate/rebase cleanly
- [Bound Bazel output base footprint and avoid custom /tmp output roots](/quest/m1/bound-bazel-output-footprint.md) - sibling Bazel disk-footprint quest (`#60`)
- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) - complementary `m2` spike for fast dev rebuilds when compiler/AnTT sources change

## Hosts

- linux
- x86_64 - verifies `rattle-proofs`, `reference-check`, `antt-tests`, and cross-worktree `build/rattle` seeding
- macos - verifies `bootstrap-static` (`check-static.sh` / `build-static.sh`) portability
