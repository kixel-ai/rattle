# [M] Authenticate proved MIR exports and support FFI and asm fn handoff for mir2llvm

## Goal

Eliminate silent confusion between proved and unproved MIR artifacts and let downstream backends (`kixel-ai/rattle2`'s `mir2llvm`/`mir2rs` and `verified compile`) consume authenticated proved MIR—including for conditional FFI verdicts and `asm fn` crates—by adding a versioned `file_header::Header` with distinct proved/conditional/unproved MIR kinds, embedding axioms and build options inside `MirFile`, enabling `rattle verdict --mir` for FFI and `asm fn` programs without an x86-64 `--image`, and requiring `--unproved` plus layout/version validation on unproved MIR/object steps.

Non-goals: implementing `mir2llvm`/`mir2rs` consumer changes in `kixel-ai/rattle2`, adding cryptographic signatures to MIR files, changing x86-64 backend proofs for `verified compile`, or replacing [`/quest/m2/mir-export-opt-metadata.md`](/quest/m2/mir-export-opt-metadata.md)'s optimization sidecar format.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ authenticate `MirFile` in place with `file_header::Header` kinds (`proved-mir`, `conditional-mir`, `unproved-mir`), extend `verdict --mir` to conditional FFI and `asm fn` programs, and gate `rattle mir` / `verified mir` / `bodies` / `object` on `--unproved` with real `Versions` and layout checks (rejected: introducing a parallel JSON/text proved-MIR container that duplicates `mir_file.rt`; leaving `mir2llvm` to compile unproved per-crate `rattle mir` separately from verdicts; keeping `rattle mir` unflagged without `--unproved`).

- **Authenticated `MirFile` container ([`rattle/compiler/cli/src/mir_file.rt`](/rattle/compiler/cli/src/mir_file.rt#L12-L23), [`rattle/compiler/cli/src/header.rt`](/rattle/compiler/cli/src/header.rt#L12-L58), [`rattle/compiler/cli/rattle/src/proved.rt`](/rattle/compiler/cli/rattle/src/proved.rt#L86-L97)):**
  - Today `mir_file::to_bytes` emits raw `encoding::to_bytes(&file)` with no `file_header::Header`, no `SOURCE_HASH`, no proved-vs-unproved kind, no target/ABI, no axioms, and no foreign-symbol metadata; `rattle verdict --mir` (proved) and `verified mir` (unproved, [`rattle/compiler/cli/verified/src/front.rt`](/rattle/compiler/cli/verified/src/front.rt#L45-L48)) produce identical bytes, and logic axioms live only in a detachable `.axioms` sidecar ([`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L542)).
  - Add distinct `Kind` variants (`ProvedMir`, `ConditionalMir`, `UnprovedMir`) in `header.rt` and prefix every `MirFile` with `header::new(kind, versions)` plus an embedded attestation payload recording target/ABI, non-default per-crate `cfg`/`env`/`edition`/`debug_assertions` options, logic axioms, and (for `ConditionalMir`) foreign imports and `asm fn` routine metadata.
  - Update `verified compile` ([`rattle/compiler/cli/verified/src/back.rt`](/rattle/compiler/cli/verified/src/back.rt#L22-L26)) and `rattle/bootstrap/recheck/recheck.sh` to validate the header: `verified compile` accepts only `ProvedMir` by default and refuses `ConditionalMir`, `UnprovedMir` (unless an explicit `--unproved` flag is given), or mismatched `SOURCE_HASH`.
- **Conditional FFI & `asm fn` support in `rattle verdict --mir` ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L458-L463), [`rattle/compiler/cli/rattle/src/proved.rt`](/rattle/compiler/cli/rattle/src/proved.rt#L86-L97), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L514-L618)):**
  - Today `check_mir()` forbids `--image` and `write_mir()` rejects `!verdict.assembly().is_empty()`, preventing `snek`/`mir2llvm` from consuming proved MIR for any crate using FFI or `asm fn` (including `rattle` itself).
  - Allow `rattle verdict --mir` on conditional verdicts without requiring an x86-64 `--image` (using `--axiom` selectors directly, checking `axioms::check`, and writing `Kind::ConditionalMir` with `ConditionalVerdict::imports()`, foreign symbol/crossing descriptions, and all logic + foreign axioms inside the file as well as `.axioms`).
  - Preserve `asm fn` metadata in `ProvedMir`/`ConditionalMir` instead of refusing, so `verified compile` rejects or lowers routines per its theorem while `mir2llvm` can inspect or lower them explicitly.
- **Fail-closed unproved MIR/object/interpret steps ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L669-L691), [`rattle/compiler/cli/src/steps.rt`](/rattle/compiler/cli/src/steps.rt#L121-L131), [`rattle/compiler/cli/rattle/src/interpret.rt`](/rattle/compiler/cli/rattle/src/interpret.rt#L18-L24)):**
  - Extend `writes_unproved` in `arguments.rt` (and `verified mir` in `cli/verified/src/options.rt`) so `rattle mir`, `verified mir`, `rattle bodies`, and `rattle object` require explicit `--unproved`, updating [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L59-L63), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh), and [`rattle/bootstrap/export-compiler-mir.sh`](/rattle/bootstrap/export-compiler-mir.sh#L31).
  - Update `steps::mir` to load via `open_for_linking` + `check_layouts` (running `lay_out()`/`check_frames()`/`UnsupportedTarget` checks that `bodies`/`object` already run) and record real dependency `Versions` instead of `Versions::none()`; have `rattle interpret` collect and verify `check_versions` across all input `.rtm` files.
- **Verification & bootstrap:**
  - Add negative CLI tests confirming: `verified compile` refuses `UnprovedMir`, `ConditionalMir`, and wrong-`SOURCE_HASH` headers; `rattle mir` / `bodies` / `object` / `verified mir` fail without `--unproved`; `rattle interpret` rejects mismatched `Versions`; and `rattle verdict --mir` succeeds for a conditional FFI program and embeds its axioms inside the file.
  - Document the updated `MirFile` header and `verdict --mir` conditional FFI workflow in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) and [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Export proved noalias, inbounds provenance, and pre-scalarized MIR for mir2llvm](/quest/m2/mir-export-opt-metadata.md) - open PR `#54` binds its optimization sidecar to exported `verdict --mir` bytes; keep checksum framing compatible
- [Add 32-bit BuildTarget and Host model for proven 32-bit MIR verdicts](/quest/m1/add-32bit-mir-target-and-host.md) - populates the target/ABI field embedded in the authenticated `MirFile` header
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - PR `#36` relies on `verdict --mir` for `mir2llvm` handoff

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
