# [M] Prove or explicitly gate/retire the unproved incremental relinker

## Goal

Close the `TODO(relink-proof)` soundness and architecture gap in [`rattle/compiler/backend/link/src/relink.rt:14-15`](/rattle/compiler/backend/link/src/relink.rt#L14-L15) (*"Nothing is proved of a patched executable"*, called solely from [`rattle/compiler/backend/codegen/src/program.rt:259`](/rattle/compiler/backend/codegen/src/program.rt#L259)) so shipped `rattle` adheres strictly to [`VISION.md`](/VISION.md)'s anti-goal against unverified shortcuts in the compiler: either (a) prove functional ELF-patching refinement for `relink/` against [`rattle/compiler/backend/link/specs/Link.antt`](/rattle/compiler/backend/link/specs/Link.antt) (establishing that patched executables satisfy the same machine-code/loading invariant as full `link()`), or (b) if incremental binary patching is unused in verified builds and redundant with fast `mir2llvm`/whole-`link` dev builds, retire `relink/` cleanly (or mechanically gate it behind explicit `--unproved` with a fail-closed refusal on any proved/verdict invocation).

Non-goals: duplicating the three concrete `relink/` bug fixes (`_input_bounds`, dangling `.rela.dyn`, `Slot.section`) owned by [`/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md`](/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md), or weakening full [`rattle/compiler/backend/link/src/lib.rt`](/rattle/compiler/backend/link/src/lib.rt)'s verified linking proof.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ add a concrete `[M]` `m2` quest to resolve `relink.rt`'s `TODO(relink-proof)` gap—which already harbored three memory-corruption/linker bugs found in our repo-wide audit—by either proving its linking contract or retiring/explicitly gating it behind `--unproved` (rejected: permanently carrying an unproved incremental ELF binary patcher inside the verified backend).

- **1. Audit real callers & cost/benefit of `Relinker` ([`rattle/compiler/backend/codegen/src/program.rt:186-270`](/rattle/compiler/backend/codegen/src/program.rt#L186-L270), [`rattle/compiler/backend/link/src/relink.rt`](/rattle/compiler/backend/link/src/relink.rt)):**
  - Inventory every CLI entry point, test, and workflow that invokes `Relinker::link_shared` (`rattle build --incremental`, `rattle/tests/unproved/sessions.sh`, etc.) and measure incremental relink wall-time savings vs. whole `link()` on representative crates.
  - Note: if [`/quest/m2/retire-quick-backend.md`](/quest/m2/retire-quick-backend.md) retires `codegen/quick` (leaving `mir2llvm` for fast multi-arch dev builds), evaluate whether `Relinker` still earns its ~1.5k LOC complexity or should be deleted outright (recording the decision cleanly in PR `## Decisions`).
- **2. Execute the cleaner long-term path (zero unverified verified-path code):**
  - **Path A (Prove `relink/`):** Add functional ELF-patching specifications in `rattle/compiler/backend/link/specs/` proving that every `Update::Patches` output applied to a valid prior linked image preserves `Link.antt`'s executable-loading and symbol-resolution invariants (no dangling `.rela.dyn` entries, valid jump stubs, valid section/permission metadata, and exact runtime symbol resolution), removing `TODO(relink-proof)` and adding negative tests.
  - **Path B (Retire or fail-closed `--unproved` gate):** If `Relinker` is not worth proving, either delete `rattle/compiler/backend/link/src/relink*` (routing incremental sessions through proved `link()`), or mechanically enforce that `Relinker` is unreachable without explicit `--unproved` (making any proved/verdict code path fail to typecheck/link against `Relinker`) and document the boundary in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
- **3. Verification:**
  - Run `bazel test //compiler/backend/link/... //tests/unproved/...` and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms.

## Related

- [Fix Linux syscall models, Stage-0 reference divergence, and incremental relinker bugs](/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md) - fixes the three live `relink/` bugs first; coordinate if landing in parallel
- [Retire codegen/quick and passes/quick-specialize (~610k lines)](/quest/m2/retire-quick-backend.md) - informs whether incremental native dev linking still has a real caller

## Hosts

- linux
- x86_64 - proves `//compiler/backend/link/...`, `//compiler:proved`, and `//compiler:verdicts`
