# [M] Delete Rust-dialect (.rs) compiler, stdlib, and test machinery

## Goal

Remove `#![dialect(Rust)]` and `.rs` Rust-dialect compilation support from `rattle/compiler/`, `rattle/reference/`, `rattle/library/{core,std}`, and `rattle/tests/dialect/`, aligning `kixel-ai/rattle` with `rattle2/VISION.md` ("Native `.rt` → MIR only"), deleting ~15k+ lines of unmaintained dialect branches and shims, and closing dialect-induced soundness interactions documented in `rattle/docs/THREAT_MODEL_DETAILS.md`.

Non-goals: removing `rattle/compiler/antt-facade/` (which is Rust code linked into the compiler, not Rattle's Rust dialect), removing `rattle/reference/` itself, or changing native `.rt` language or stdlib semantics.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ delete `.rs` Rust-dialect support once [`/quest/m4/migrate-off-rust-dialect.md`](/quest/m4/migrate-off-rust-dialect.md) clears the last remaining production and non-dialect test usages (rejected: keeping `.rs` dialect support despite `rattle2/VISION.md` and `quest/README.md` declaring it a non-goal).

- **Delete compiler & reference dialect plumbing:**
  - Remove `#![dialect(Rust)]`, `--edition`, and `.rs` file-mode handling from [`/rattle/compiler/resolve/src/collect/options.rt`](/rattle/compiler/resolve/src/collect/options.rt), [`/rattle/compiler/driver/src/modules/rs_files.rt`](/rattle/compiler/driver/src/modules/rs_files.rt), `rattle/compiler/syntax/expand/src/{contracts,conditions}.rt`, `rattle/compiler/elaborate/`, `rattle/compiler/types/src/lang.rt`, `rattle/compiler/cli/`, and `rattle/reference/` (keeping `reference-check` green).
  - Fail loudly with a clear error if passed a `.rs` source file or `#![dialect(...)]` attribute.
- **Delete stdlib dialect-only shims & tests:**
  - Remove dialect-only `core`/`std` modules and lang items that become unreachable (`rattle/library/core/src/lang/rust*`, `rattle/library/std/src/lang.rt` dialect re-exports, `rattle/library/std/src/targets.rt` dialect `MutexGuard` targets, `rattle/library/third_party/hashbrown/std/src/collections/hash_map/loose.rt`, `rattle/library/third_party/rust/std/src/collections/btree_map/raw_entry.rt` where dialect-only), verifying no native `.rt` item or proof depends on them.
  - Delete `rattle/tests/dialect/` (221 files, ~12.4k lines) and update [`/rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`/rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`/rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), and [`/rattle/README.md`](/rattle/README.md) to reflect native-`.rt`-only compilation.
- **Bootstrap & verification:**
  - Check whether removing dialect lang items requires a bootstrap migration note in [`/rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) (confirm an existing pre-PR `rattle/build/rattle` can build the tree cleanly via `./bootstrap.sh build/rattle`, or document the migration commit if not).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`reference-check`, `rattle-proofs`) and confirm `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms or unproved modules.

## Required

- [Migrate remaining production modules and non-dialect tests off Rust dialect](/quest/m4/migrate-off-rust-dialect.md) - clears the remaining production `#![dialect(Rust)]` modules and non-dialect tests before removing the feature

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling frontend/contract soundness cleanup

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
