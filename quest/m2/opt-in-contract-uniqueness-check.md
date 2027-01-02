# [S] Add opt-in functional and partial contract uniqueness checks (--tight / --keep)

## Goal

Add strictly opt-in functional and partial contract uniqueness checks (`--tight` and `--keep`) inside `rattle theorem`, generating and checking functional determinism across both return values and mutable/pinned output states — `∀ args_in mut_new₁ mut_new₂ r s. req (args_in, mut_new₁) → req (args_in, mut_new₂) → ens (args_in, mut_new₁) r → ens (args_in, mut_new₂) s → keep (mut_new₁, r) ≡ keep (mut_new₂, s)` — directly over elaborated AnTT contract terms (while rejecting vacuous unsatisfiable preconditions via `requires-never_met`) and emitting fail-closed `Proved` / `Unknown(reason)` JSON results.

Keep the check strictly opt-in (valid contracts are frequently relational or intentionally multi-outcome) and strictly standalone outside the executable `rattle verdict` / `IsCompiledFrom` TCB: on any valid CLI invocation, uniqueness check outcomes (`Proved` or `Unknown`) must never alter `.theorem` bytes, accepted axioms, or exit status (whereas malformed CLI flags, unmatched `--keep` selectors, or ill-typed `--keep` projections fail closed at CLI/elaboration time so typos never silently succeed).

Non-goals: enabling uniqueness checking by default in `rattle theorem`, conflating solver timeouts/step limits/skips/unsatisfiable preconditions with uniqueness or failing crate proof verdicts on non-functional contracts, synthesizing `.rt` wrapper crates in `snek`, or implementing cross-revision refinement (owned by [`/quest/m2/compiler-contract-refinement-check.md`](/quest/m2/compiler-contract-refinement-check.md)).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` for [`#207`](https://github.com/kixel-ai/rattle/issues/207)): ✅ place `--tight` / `--keep` behind an explicit opt-in inside `rattle theorem` mirroring `weak.rt`'s standalone post-theorem check architecture, quantifying `&mut`/`&pin mut` `.new` post-states separately across the two runs and gating `Proved` on non-vacuous `requires` (rejected: enabling uniqueness by default when valid contracts are often relational; sharing a single `&mut` `.new` binder across runs; emitting `Proved` when `requires` is proved unsatisfiable; synthesizing `.rt` wrappers in `snek`; coupling single-crate uniqueness into two-revision `rattle contract-refine`).

- **1. CLI option parsing & fail-closed validation ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L184-L398), [`rattle/compiler/proving/prover/src/select.rt`](/rattle/compiler/proving/prover/src/select.rt)):**
  - Add `--tight` (full functional uniqueness: `keep = λ x. x`, checking both return values and any `&mut`/`&pin mut` `.new` post-states) and repeatable `--keep ITEM=PROJ` (partial uniqueness over an elaborated AnTT projection `keep (mut_new, r) ≡ keep (mut_new', s)`) on `Step::Theorem`, registered in `arguments.rt`'s exhaustive per-step allowlist if present (or directly in `Arguments::parse`).
  - Mirror `--weak-contracts` validation ([`arguments.rt:388-395`](/rattle/compiler/cli/src/arguments.rt#L388-L395)): refuse `--tight` / `--keep` outside `Step::Theorem`, refuse `--tight` with `--trial` (since a trial theorem exports no contracts), refuse `--keep` without `--tight`, and fail closed with a CLI error if any `--keep` item selector matches no function in the crate so typos never silently succeed.
- **2. Sound uniqueness obligation generation over elaborated AnTT terms ([`rattle/compiler/proving/statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt#L421-L550), [`rattle/compiler/proving/statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt#L763-L780), [`rattle/compiler/proving/prover/src/theorem/weak.rt`](/rattle/compiler/proving/prover/src/theorem/weak.rt#L45-L95), [`rattle/compiler/proving/prover/src/theorem.rt`](/rattle/compiler/proving/prover/src/theorem.rt#L450-L470)):**
  - Follow `weak.rt`'s standalone post-theorem checking design: run each uniqueness check in an isolated AnTT `Project` beside `checked: &Interface` so no refusal, step limit, or timeout can ever affect `Layers`, `Interface`, `rattle verdict`, or `IsCompiledFrom`, and introduce zero axioms.
  - **Sound `&mut` / `&pin mut` post-state handling:** `parameter_binders` ([`statements/src/functions.rt:763-780`](/rattle/compiler/proving/statements/src/functions.rt#L763-L780)) binds a single parameter value holding both `.old` and `.new`. Sharing that single binder across both runs would equate `.new` by construction and vacuously report `Proved` for `fn sort(v: &mut Vec<u32>) ensures { ⊤ }`. Instead:
    - For top-level `&mut` / `&pin mut` parameters, share only `.old` across the two runs, quantify two independent `.new` post-states (`mut_new₁`, `mut_new₂`) alongside two return values (`r`, `s`), include integer range facts (`question_binders`, [`statements/src/functions.rt:491-530`](/rattle/compiler/proving/statements/src/functions.rt#L491-L530)) for all inputs and both output runs, and require `keep (mut_new₁, r) ≡ keep (mut_new₂, s)`.
    - For any function containing nested/composite mutable references whose `.new` post-states cannot be split independently by the generator, fail closed to `Unknown(SkippedReason)` — NEVER share `.new` across runs.
  - **Guard against vacuous unsatisfiable preconditions:** run the existing `requires-never_met` check alongside each uniqueness obligation; whenever AnTT proves no arguments meet `requires`, emit **`Unknown(UnsatisfiableRequires)`** rather than a vacuous `Proved`.
  - **Strict `--keep` elaboration:** elaborate `--keep` projections in the function's contract scope and fail closed with an explicit elaboration error (non-zero exit) if a projection is ill-typed or unbound, never silently falling back to trivial equality.
  - Record every construct skipped from uniqueness checking (`main`, closures, `async fn`, trait/impl methods, opaque `impl Trait` returns, starred `requires*`/`ensures*`, `io` clauses, unsplit nested `&mut` parameters, or functions without `ensures`) as an explicit `Unknown(SkippedReason)` rather than silently omitting it.
- **3. Fail-closed `Proved` / `Unknown(reason)` JSON reporting ([`rattle/compiler/cli/rattle/src/sources.rt`](/rattle/compiler/cli/rattle/src/sources.rt#L126-L143), [`rattle/compiler/cli/src/failure.rt`](/rattle/compiler/cli/src/failure.rt#L61-L82), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L645-L654)):**
  - Emit structured per-function `Proved` or `Unknown` (`Timeout`, `StepLimit`, `TacticRefusal`, `UnsatisfiableRequires`, `SkippedReason`, `EnvironmentError`) records under a dedicated top-level `uniqueness` array on the `--diagnostic-format json` report object (mirroring Quest 1's top-level `weak_contracts` key and keeping `diagnostics` strictly for errors and `weak-contract` warnings).
  - Never conflate timeouts, step limits, unsatisfiable preconditions, or skipped items with `Proved`, and document `--tight` and `--keep` in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **4. Regression tests & bootstrap migration gate:**
  - Add prover tests in `rattle/tests/prover/` verifying:
    - Functional contract (`ensures { result ≡ x + 1 }`) -> `Proved` under `--tight`, with byte-identical `.theorem` output vs plain `rattle theorem`.
    - `&mut` soundness: `fn loose_mut(v: &mut u8) ensures { ⊤ }` -> `Unknown(TacticRefusal)` (never `Proved`), while `fn set_one(v: &mut u8) ensures { v.new ≡ 1 }` -> `Proved`.
    - Vacuous precondition guard: `fn never(x: u8) -> u8 requires { x ≤ 2 } requires { 5 ≤ x } ensures { result ≤ 255 }` -> `Unknown(UnsatisfiableRequires)` (never `Proved`).
    - Relational/non-functional contract (`ensures { result ≥ x }`) -> `Unknown(TacticRefusal)` under `--tight`, and a multi-field relational contract whose primary field is uniquely determined -> `Proved` under `--tight --keep <item>=<proj>`.
    - Tight `--max-proof-steps` -> `Unknown(StepLimit)`; skipped constructs (`async fn`, closures, starred/`io` clauses) -> `Unknown(SkippedReason)`; `--tight --trial`, `--keep` without `--tight`, unmatched `--keep` selector, and ill-typed `--keep` projection -> CLI/elaboration error refusal.
  - **Bootstrap migration gate ([`AGENTS.md`](/AGENTS.md)):** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document the CLI options in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), and pass `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or unproved modules.

## Required

- [Upgrade contract-list to v2 public-contract closure and emit structured weak-contract Unknown outcomes](/quest/m2/contract-list-v2-closure-and-weak-unknown.md)

## Related

- [#207](https://github.com/kixel-ai/rattle/issues/207) - parent tracking issue (closed by [`/quest/m2/compiler-contract-refinement-check.md`](/quest/m2/compiler-contract-refinement-check.md))
- [Add compiler-owned cross-revision contract refinement check (rattle contract-refine)](/quest/m2/compiler-contract-refinement-check.md) - parallel cross-revision refinement check
- https://github.com/kixel-ai/snek/issues/838 - `snek audit --tight` consumer

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` changed) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
