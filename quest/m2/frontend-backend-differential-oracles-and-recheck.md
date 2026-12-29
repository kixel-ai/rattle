# [M] Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both

## Goal

Close the three largest untested TCB assumptions in [`rattle/docs/THREAT_MODEL.md`](/rattle/docs/THREAT_MODEL.md) with automated independent verification: (1) a differential frontend/backend fuzzer over [`rattle/tests/random`](/rattle/tests/random/BUILD.bazel) comparing `rattle interpret`, `baseline`, `O3`, and `rustc` (`// twin:` cases), (2) a Lean ↔ AnTT differential equivalence oracle for [`x86-model/`](/x86-model/build_all.sh) (plus auditing `x86-examples`/`x86-demo` execution health), and (3) an automated independent [`recheck.sh`](/rattle/bootstrap/recheck/recheck.sh) (`KERNEL=both`) check on `cat` and `verified` claims so `rattle` is never the sole judge of its own proofs.

Non-goals: formally verifying surface-Rattle-to-MIR lowering in this quest (deferred until after `#![dialect(Rust)]` deletion shrinks the frontend), modifying `x86-model` instruction semantics except to fix genuine Lean↔AnTT discrepancies uncovered by the oracle, or running multi-hour rechecks on every fast pre-push hook (wire as explicit `just` / scheduled / path-scoped verification tasks).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ close the untested frontend miscompilation, Lean-vs-AnTT `x86-model` equivalence, and self-judging `rattle` binary gaps with automated differential oracles and `recheck.sh` `KERNEL=both` in `m2` (rejected: leaving [`THREAT_MODEL.md:41,63`](/rattle/docs/THREAT_MODEL.md#L41) as unverified manual caveats permanently).

- **Frontend/backend differential oracle ([`rattle/tests/random/BUILD.bazel`](/rattle/tests/random/BUILD.bazel), [`rattle/tests/random/README.md`](/rattle/tests/random/README.md)):**
  - Build a deterministic seeded differential test harness around `random_program` that generates pruned valid programs (covering native `.rt` features plus `// twin:` cases), runs each through `rattle interpret`, `rattle` `--baseline`, `rattle` `-O3`, and (where syntax matches) `rustc`, and asserts identical stdout/exit status across all executors.
  - Coordinate with [`/quest/m2/migrate-tests-off-rust-dialect.md`](/quest/m2/migrate-tests-off-rust-dialect.md): because `rattle/tests/random/src/topics/` and `support.rt` currently emit `#![dialect(Rust)]` cases for `// twin:`, port them to native `.rt` (with `// twin:` comments for `rustc`) either here if this lands first or inherit that migration if `migrate-tests-off-rust-dialect.md` lands first, so `rustc` comparisons stay green after Rust-dialect deletion.
  - Wire a fast fixed-seed suite (`N` seeds, bounded runtime) into `quest.toml` (`tier = "pr"`, scoped to `rattle/compiler/{syntax,resolve,typeck,elaborate,lower,interpreter,backend}/**`) plus an opt-in `just fuzz-frontend` recipe for deeper seeded sweeps.
- **`x86-model` Lean ↔ AnTT equivalence oracle & `x86-examples`/`x86-demo` audit ([`x86-model/build_all.sh`](/x86-model/build_all.sh), [`x86-model/x86/antt/README.md`](/x86-model/x86/antt/README.md)):**
  - Today [`THREAT_MODEL.md:41`](/rattle/docs/THREAT_MODEL.md#L41) admits *"We test its Lean version and assume that the AnTT version is equivalent"* (and [`THREAT_MODEL.md:63`](/rattle/docs/THREAT_MODEL.md#L63) documents silent frontend miscompilations), while [`quest.toml:150-157`](/quest.toml#L150-L157) excludes `x86-model/{x86/lean,x86-user/lean,x86-run,x86-demo,x86-examples}` entirely.
  - Build a differential test harness that evaluates a representative corpus of x86-64 instructions, decoders/encoders, flag/arithmetic edge cases, and `UserMachine` syscall transitions in both Lean (`x86/lean`, `x86-user/lean`) and AnTT (`antt nf` on `x86/antt`, `x86-user/antt`) and fails on any semantic divergence.
  - Wire a path-scoped `[tests.x86-model-equiv]` task in `quest.toml` triggered by edits to `x86-model/x86/**` or `x86-model/x86-user/**`.
  - Verify whether `x86-model/x86-demo` and `x86-model/x86-examples` still run cleanly as whole-application validation evidence (per [`README.md:59-61`](/README.md#L59-L61), [`x86-model/README.md:43-52`](/x86-model/README.md#L43-L52), and `x86-model/build_all.sh`); keep working whole-application checks intact, and only propose retiring any broken/unmaintained example after running it and listing required updates to [`README.md`](/README.md), [`x86-model/README.md`](/x86-model/README.md), and [`x86-model/build_all.sh`](/x86-model/build_all.sh).
- **Automated independent `recheck.sh` `KERNEL=both` gate ([`rattle/bootstrap/recheck/recheck.sh`](/rattle/bootstrap/recheck/recheck.sh), [`rattle/bootstrap/recheck/claims/`](/rattle/bootstrap/recheck/README.md)):**
  - Add reproducible, cgroup-memory-bounded `just recheck-cat` (`claims/cat.antt` with `--//bazel:keep_proof_caches=true` and `KERNEL=both`) and `just recheck-verified` (`claims/verified.antt` for releases/logic/kernel edits) using a **dedicated Bazel `--output_base`** (so toggling `--//bazel:keep_proof_caches=true` never invalidates the default output base's proof actions used by `rattle-proofs`).
  - Measure wall time and peak RSS of `just recheck-cat` (`KERNEL=both`) first; promote it to a path-scoped `pr` check on `rattle/logic/**`, `rattle/bootstrap/recheck/**`, and `antt/kernels/**` only if it fits cleanly within the cgroup memory/time budget (otherwise keep it as a documented `just` / scheduled release gate), coordinating cleanly with PR `#116` (`antt-fail-closed-cli-config-and-rechecker`).
- **Verification:**
  - Run the differential frontend/backend suite (confirming a deliberately injected lowering/interpreter mismatch fails loudly), run the `x86-model` Lean↔AnTT equivalence suite on an x86-64 Linux host with Lean/AnTT, and run `just recheck-cat` with `KERNEL=both` end to end.
  - Update [`rattle/docs/THREAT_MODEL.md`](/rattle/docs/THREAT_MODEL.md) to reflect the active automated oracles.

## Related

- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - sibling `m1` `quest.toml` verification gate expansion
- [Make AnTT CLI, antt-project.json, and antt-core independent rechecker fail closed](/quest/m2/antt-fail-closed-cli-config-and-rechecker.md) - open PR `#116` hardens `recheck.sh` and `antt-core`
- [Wire recursion-audit, stack_test, and rattle_format --check](/quest/m2/wire-assurance-gates-and-format-check.md) - open PR `#104` adds `just recheck` for AnTT libraries

## Hosts

- linux
- x86_64 - runs `random_program` differential execution, Lean↔AnTT `x86-model` oracle, and `recheck.sh` `KERNEL=both`
