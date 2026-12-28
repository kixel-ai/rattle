# [M] Support asm fn routines in rattle conditional-verdict

## Goal

Enable `rattle conditional-verdict` (used by hosted programs that call foreign C/Rust code via `snek` / `rattle2`) to link verified `asm fn` routines alongside `extern "C"` imports instead of failing with `Error::NoAxiom(..., "it is an asm fn")`, backed by a combined imports-plus-routines linking theorem in `rattle/logic` and zero new axioms.

Non-goals: proving arbitrary unverified inline assembly, relaxing `--processor` AVX-512 verdict notes, or lifting the large static-array proving cap (owned by [`/quest/m2/large-static-arrays.md`](/quest/m2/large-static-arrays.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ unblock verified `asm fn` routines inside hosted FFI crates checked with `conditional-verdict` in `m2`.

- **Combined imports-plus-routines linking theorem ([`rattle/logic/foreign/src/Linking/Program.antt`](/rattle/logic/foreign/src/Linking/Program.antt), `rattle/logic/swapping/`):**
  - Today `correct_assuming` in `rattle/logic/foreign/src/Linking/Program.antt` takes a `KnownHost` and overwrites its `foreign` field, while `knowing_routines` returns `KnownHostWith host (trees_of routines)`—so a program with both `extern "C"` imports and `asm fn` routines cannot compose the two theorems directly.
  - Prove a combined linking theorem in `rattle/logic/foreign` (or `rattle/logic/swapping`) that composes foreign imports and verified `asm fn` routine trees on the same host cleanly with zero new axioms.
- **Prover staging & CLI wiring ([`rattle/compiler/proving/prover/src/verdict/staged.rt`](/rattle/compiler/proving/prover/src/verdict/staged.rt), [`assuming.rt`](/rattle/compiler/proving/prover/src/verdict/assuming.rt), [`rattle/compiler/cli/rattle/src/proofs.rt:582`](/rattle/compiler/cli/rattle/src/proofs.rt#L582), [`hosted.rt`](/rattle/compiler/cli/rattle/src/hosted.rt)):**
  - Update `staged.rt` so the `has_imports` branch handles `has_imports && has_routines` (applying the new combined linking theorem) instead of returning before reaching `has_routines`.
  - Remove the unconditional `Error::NoAxiom(..., "it is an asm fn")` rejection at `assuming.rt:202-204` and hardcoded `has_routines: false` at line 304; thread `allows_avx512`, `assembling::uses_avx512`, `assembling::define`, `has_routines: !assembled.is_empty()`, and `note_processor` into `Prover::check_assuming`, `proofs::conditional_verdict`, and `hosted::write_executable`, matching `verdict.rt`.
- **Verification & bootstrap:**
  - Add an integration test proving a hosted crate with **both** an `extern "C"` import and a verified `asm fn` passes `rattle conditional-verdict` and respects `--processor` AVX-512 gating and verdict notes.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Admit AVX-512 IFMA, VBMI, and VBMI2 instructions in asm fn](/quest/m4/proved-avx512-ifma-vbmi-intrinsics.md) - `m4` `asm fn` consumers that benefit from `conditional_verdict` routine support
- [Lift large static byte-array proving cap above 65,536 scalars](/quest/m2/large-static-arrays.md) - sibling `m2` FFI/asset proving fix

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running `conditional_verdict` + `asm fn` integration tests, and proving `logic/foreign` + `//compiler:proved` + `//compiler:verdicts` require x86-64 Linux
