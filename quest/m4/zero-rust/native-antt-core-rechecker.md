# [M] Build native-Rattle antt-core: standalone zero-elaborator rechecker and built-in relocation

## Goal

Implement the standalone zero-axiom, `#[never_panics]` native-Rattle rechecker binary `rattle/compiler/antt-core/` (`antt-core`) replacing [`antt-core`](/antt/crates/antt-core/Cargo.toml) (`17` `.rs` files, ~2.2k non-test LOC) — reading `.oantt` folders, GNU `ar` `.a` archives, and `.core.antt` files with zero elaborator dependency and re-checking every item directly through `rattle/compiler/antt-kernel` — and relocate `antt/crates/antt-core/built-in/*.core.antt` to `antt/builtin/core/` (covered by the `antt/builtin/**` freshness hashes and gates wired in `antt-base`).

Non-goals: building the surface elaborator or `antt` CLI (owned by later waves), or deleting Rust `antt-core` / `kernels/proved` yet (owned by [`/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md`](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; updated `antt.BUILD.bazel` / stamp checks for `antt/builtin/core/` after PR `#247` round-2 review): ✅ give `antt-core` its own focused `[M]` quest gated on PR `#232`'s finished cubical/inductive kernel phases so its full-library differential recheck parity against Rust `antt-core` (`kernels/proved`) is genuinely executable when claimed, and relocate `built-in/*.core.antt` into `antt/builtin/core/` while updating `antt.BUILD.bazel` and verifying freshness-hash sensitivity (rejected: claiming `antt-core` before `antt-kernel` Phases 2–3 exist; leaving `built-in/*.core.antt` inside `antt/crates/`).

- **1. Relocate shared built-in core texts (`antt/builtin/core/`):**
  - Move `antt/crates/antt-core/built-in/{char,nat,prim,string}.core.antt` to `antt/builtin/core/` (already covered by `antt/builtin/**` in `steps.sh`, `rattle-proofs.sh`, `quest.toml`, `nightly.yml`, and `antt_src.bzl` from `antt-base`), and embed them in native `antt-core` using the `antt-base` Bazel/`bootstrap.sh` embedding mechanism (respecting Rattle's `include_str!` crate-root containment rule in `paths.rt`).
  - Update Rust `antt-core`'s `include_str!` paths and [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel) globs in the same PR so both binaries read the exact same files with zero drift, and confirm editing a moved `.core.antt` file invalidates `hash_image` and selects `antt-tests`/`rattle-proofs`.
- **2. Standalone zero-elaborator rechecker (`rattle/compiler/antt-core/src/`):**
  - Implement the `antt-core` CLI (`--show`, `--allow-axioms`, `--hashes`, `--allow-native-ext`, `--step-limit`, `--memory-limit`, `--arena-nodes`, `--process-memory`, `--stack-size`, `-j`), reading `.oantt` directories, GNU `ar` `.a` archives (ignoring Rattle driver metadata members `rests/`, `sum/all`, `/passes`), and `.core.antt` files in topological dependency order.
  - Enforce mechanically in `rattle/compiler/antt-core/BUILD.bazel` that `antt-core` depends ONLY on `antt-base`, `antt-kernel`, `antt-terms`, and `antt-text` (zero elaborator, cache-policy, or tactic crates!).
- **3. Full differential recheck parity & verification:**
  - Differentially compare `//compiler/antt-core:antt-core` against Rust `antt-core` (`--kernel proved` and `--kernel new`) across `antt/lib`, `antt/port`, `rattle/logic`, and negative/forged-axiom/truncated-archive fixtures, asserting 100% identical exit codes, `--hashes`, and `--show` output.
  - Prove `//compiler/antt-core/...` (`bazel test`, `0 unproved`, `0` new axioms, non-vacuous verdict) and pass `quest test --tier pr`.

## Waiting

- kixel-ai/rattle: PR `#232` lands Phases 2–3 of the native-Rattle proof kernel (`proved-native-rattle-antt-kernel-checker.md` and `proved-native-rattle-antt-kernel-inductives.md`), then wire both into `## Required` (check with `gh pr view -R kixel-ai/rattle 232 --json state`)

## Required

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - Phase 1 kernel foundation (plus PR `#232` Phases 2–3 via `## Waiting`)
- [Build native-Rattle antt-core-text: .core.antt parser/printer, kernel door, and digests](/quest/m4/zero-rust/native-antt-core-text.md) - provides `.core.antt` parsing/printing, `door`, and content hashes

## Related

- [Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate](/quest/m4/zero-rust/native-antt-cli-and-parity.md) - pairs native `antt` with native `antt-core` in `recheck.sh`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-core/...` and runs full differential recheck parity against Rust `antt-core`
