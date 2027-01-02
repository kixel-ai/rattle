# [S] Decide and execute keep-or-retire for unproved dev-only incremental relinker after quick retirement

## Goal

Re-evaluate whether the unproved dev-only incremental ELF binary patcher in [`rattle/compiler/backend/link/src/relink.rt`](/rattle/compiler/backend/link/src/relink.rt) (~1.5k LOC, `TODO(relink-proof)`, called solely from [`rattle/compiler/backend/codegen/src/program.rt:259`](/rattle/compiler/backend/codegen/src/program.rt#L259)) still earns its maintenance burden once [`/quest/m2/retire-quick-backend.md`](/quest/m2/retire-quick-backend.md) retires `codegen/quick` (leaving `mir2llvm` for fast multi-arch dev builds and proved `link()` for verified builds): measure incremental relink savings against whole `link()`, and either delete `rattle/compiler/backend/link/src/relink*` (routing `rattle build --incremental` through proved `link()`) or document the concrete benchmark justifying keeping it strictly behind the existing `--unproved` gate.

Note: `rattle` already prevents `Relinker` from reaching any verified path—`check_incremental` in [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt) refuses `--incremental`/`--watch` outside `Step::Build`, `check_unproved` there refuses `Step::Build` without `--unproved`, and verdicts always invoke proved `link()`.

Non-goals: duplicating the three concrete `relink/` bug fixes (`_input_bounds`, dangling `.rela.dyn`, `Slot.section`) owned by [`/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md`](/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md), writing an ELF-patching refinement proof for dev-only code, or modifying proved [`rattle/compiler/backend/link/src/lib.rt`](/rattle/compiler/backend/link/src/lib.rt).

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; narrowed after round-1 review verified that `check_incremental` and `check_unproved` in `arguments.rt` already enforce `--unproved` on `Relinker`): ✅ keep a focused `[S]` post-`retire-quick-backend.md` pruning decision for `relink/` so we delete ~1.5k lines of bug-prone dev-only binary-patching code if whole `link()` + `mir2llvm` renders it redundant (rejected: re-implementing `--unproved` gating that already exists; writing a 1.5k-LOC ELF-patching refinement proof for dev-only code).

- **1. Measure `Relinker` vs. proved whole `link()` (`rattle/compiler/backend/codegen/src/program.rt:186-270`, `rattle/tests/unproved/sessions.sh`):**
  - After `codegen/quick` is retired, benchmark incremental `rattle build --unproved --incremental` with `Relinker` vs. whole `link()` on representative crates and inventory remaining callers.
- **2. Execute the cleaner long-term path:**
  - **Delete (preferred if whole `link()` is fast enough or `mir2llvm` owns dev loops):** Delete `rattle/compiler/backend/link/src/relink.rt`, `rattle/compiler/backend/link/src/relink/`, `Relinker`'s proofs (`Relink.antt` and `Relink/` under both `link/proofs/Answers/` and `link/proofs/Invariants/`) and its tests (`link/tests/src/relink.rt`, `link/tests/proofs/Invariants/ForTests/Relink.antt`). `codegen/src/program.rt` also uses `share`, `unshare` and `Update` from there: move the first two beside `link()`, and give `Program::link` another return type. Then route `codegen::Program` through proved `link()` (or remove incremental binary patching cleanly), and update [`rattle/tests/unproved/sessions.sh`](/rattle/tests/unproved/sessions.sh).
  - **Keep (only if benchmarks show a decisive dev-loop win):** Record the measured speedup in `rattle/compiler/backend/link/src/relink.rt` and leave `Relinker` strictly behind `arguments.rt`'s existing `--unproved` gate.
- **3. Verification:**
  - Run `bazel test //compiler/backend/link/... //tests/unproved/...` and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms.

## Required

- [Retire codegen/quick and passes/quick-specialize (~610k lines)](/quest/m2/retire-quick-backend.md) - settles native dev-codegen usage first so the keep-vs-delete decision for `relink/` is grounded in the post-`quick` architecture

## Related

- [Fix Linux syscall models, Stage-0 reference divergence, and incremental relinker bugs](/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md) - fixes the three live `relink/` bugs in the meantime

## Hosts

- linux
- x86_64 - benchmarks and proves `//compiler/backend/link/...`, `//compiler:proved`, and `//compiler:verdicts`
