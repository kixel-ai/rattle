# Working with this repository

Read [VISION.md](VISION.md) when weighing direction, architecture, or deletions.

Rattle is a Rust-like language whose contracts and proofs are written in AnTT. Neither is Rust, Lean, or Agda — read the matching skill before writing either:

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |

## Platforms (proving vs. x86-64 backend)

Rattle is **not** x86-64-only for users: [`kixel-ai/snek`](https://github.com/kixel-ai/snek) runs Rattle proving natively on x86-64 Linux, ARM64 Linux, and ARM64 macOS and compiles portable 64-bit MIR via `mir2llvm` (+ `mir2llvm-tv`) to 64-bit Linux, Apple, Android, and Windows libraries/hosted binaries, to `wasm32` (not covered by the 64-bit verdict; 32-bit arithmetic relies on runtime checks), or via `mir2rs` to Rust crates. In this repo, the built-in verified machine-code backend (`x86-model`), `asm fn`, 5-stage Bazel bootstrap, `std`'s Linux syscall layer, and the whole-program verdict/MIR attestation (`x86_64-linux`/`sysv`) remain tied to the 64-bit Linux model (multi-OS `#![targets(...)]` is tracked in `#241`, Windows hosted runtime in `#236`).

## Fast loop & bootstrapping

- **Avoid unseeded `./bootstrap.sh` from scratch (4–6 h) unless testing stage-1/reference bootstrap or no cache entry or seed exists.** In a fresh worktree where `rattle/build/rattle` is absent, set `RATTLE_COMPILER_CACHE` and run `./bootstrap.sh --from-cache` (or let `scripts/rattle-proofs.sh` reuse a verified entry; `--from-cache` never verifies a seed migration or stage 4/5 equivalence). To run a full 5-stage `stage4 == stage5` bootstrap, seed from an existing verified binary: `cd rattle && ./bootstrap.sh /abs/path/to/seed-rattle` (~45 min).
- **Iterate fast before full gates:** use `quest test --tier pr` (reuses the cached `build/rattle` of `proved` for `library/`-only changes with zero compiler rebuild, builds 1-stage `build/rattle-dev` incrementally for `compiler/`/`logic/`/`antt/` changes, and proves affected Bazel targets), `bazel run //PKG:NAME.dev -- --only PREFIX` for proof loops, `rattle build --unproved` for quick experiments, and targeted `cargo test` / `antt/devloop.sh <crate>` for AnTT edits.
- **Keep `build/rattle-dev` or `build/rattle` fresh** — `scripts/rattle-proofs.sh` enforces fail-closed AnTT, compiler, and stated-logic stamps automatically, whereas direct `bazel run` / `bazel test` commands do not verify stamps and default to `//:bootstrapped` (`build/rattle`) and `@antt_src//:antt`. After editing compiler, logic, or AnTT sources, match the `compiler=` mode reported by `quest test --tier pr`: pass `--//bazel:rattle=//:development` only after a `development` (`./bootstrap.sh --dev`) build, use the default `//:bootstrapped` when `build/rattle` was provisioned via cache hit or 5-stage bootstrap, and pass `--//bazel:antt=//:built_antt` when `build/cargo/release/antt` is already present to avoid recompiling `@antt_src` and invalidating `AnttCheck` actions.

## Landing gates (fail closed)

The author proves what a PR touches, the batched `quest-land` merge queue compiles and tests in under 10 minutes, and `nightly.yml` proves `main` after each merge. It moves the `proved` branch to each commit that passes.

- **Ship only from `proved`:** Releases, published compilers and other repositories' pins take a commit on `proved`, never `main`'s tip.
- **Zero new axioms or `unproved` modules:**
  - **PR tier (`quest test --tier pr`):** Before queueing, proves affected `//library/*`, `//compiler/...`, `//tools/...`, and `//tests/...` targets (plus `//library/core` whenever prover/logic/AnTT/Bazel changes) using the cached `build/rattle` of `proved` (for library-only diffs) or 1-stage `build/rattle-dev` (for compiler/logic/AnTT diffs).
  - **Merge-queue batch gate (`just ci`, the gate tier's tests tagged `merge`):** Runs once per batched `quest-land` candidate (up to 8 PRs), compiles every crate and runs every test that needs no proof (`--//bazel:prove=false`). A rule that reads a proof sets `target_compatible_with = NEEDS_PROOF`, and the gate skips its targets.
  - **After each merge and daily (`quest test --tier nightly`):** Proves the full suite plus `//compiler:runs`, with a 5-stage byte-identical `stage4 == stage5` O3 PGO bootstrap if the compiler changed (always, in the daily run), and then publishes `build/rattle` to `RATTLE_COMPILER_CACHE`.
- **When `main` isn't proved** (`nightly.yml` opens an issue with the failing run): Fix it within 45 minutes or revert the PR that broke it. Revert at once if it broke a soundness check, the proof kernel or the bootstrap. Once `main` is over 20 commits or 4 hours ahead of `proved`, `scripts/check-proved-lag.sh` lets only fixes, reverts and documentation land.
- **AnTT changes:** Run `antt/devloop.sh --landing` (or full `antt/devloop.sh` for cache, concurrency, kernel, or limit edits) plus `rattle/bootstrap/check-static.sh` on Linux and macOS. Keep `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` in every AnTT Cargo profile.
- **Bootstrap migrations:** Any PR touching `rattle/bootstrap.sh`, `rattle/bootstrap/**`, `rattle/reference/**`, `rattle/compiler/cli/**`, `rattle/compiler/lower/src/built_in.rt`, `rattle/compiler/lower/src/emitter*`, `rattle/library/core/src/intrinsics*`, or `rattle/third_party/*/{bootstrap,reference,compiler/cli}/**` runs a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical stages 4 and 5 on `x86_64-linux` (enforced by `scripts/rattle-proofs.sh`) and must document any migration steps in [rattle/bootstrap/README.md](rattle/bootstrap/README.md).
- **Off-x86-64 host builds:** Keep `rattle/bootstrap/export-compiler-mir.sh`, `build-static.sh`, and `check-static.sh` green across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` for `kixel-ai/snek`'s `mir2llvm` pipeline.
- **Prefer mechanical checks and ruthless pruning:** Turn recurring invariants into compiler errors, kernel assertions, or `quest.toml` gates instead of adding prose here; delete dead layers rather than adding compatibility shims.

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
