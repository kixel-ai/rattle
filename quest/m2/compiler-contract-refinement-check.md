# [M] Add compiler-owned cross-revision contract refinement check (rattle contract-refine)

## Goal

Add a compiler-owned, standalone cross-revision contract refinement CLI step (`rattle contract-refine`) that loads two revisions' elaborated `.contracts` AnTT interfaces under matching trusted assumptions and mechanically discharges sound contract compatibility obligations — one-way refinement for concrete exported functions/impls (`old_req ⇒ new_req`, `old_req ∧ new_ens ⇒ old_ens`, `old_req ∧ old_total_if ⇒ new_total_if`, `old_req ∧ new_panics_only_if ⇒ old_panics_only_if`, and per-function effective allowance monotonicity) and bidirectional equivalence for downstream-implementable public traits — emitting a sound, machine-readable 3-way JSON verdict: `Proved`, `Incompatible`, or `Unknown`.

Keep the entire refinement check strictly outside the executable `rattle verdict` / `IsCompiledFrom` trusted computing base: it operates beside `.contracts`, never mutates crate `.theorem` artifacts, and introduces zero new axioms.

Non-goals: synthesizing `.rt` wrapper crates from `contract-list` text, building a separate unverified Rust AnTT evaluator/implication engine in `snek`, implementing single-crate opt-in functional uniqueness (`--tight` / `--keep`, owned by [`/quest/m2/opt-in-contract-uniqueness-check.md`](/quest/m2/opt-in-contract-uniqueness-check.md)), or inferring `Incompatible` from solver timeouts, step limits, or tactic refusals.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` for [`#207`](https://github.com/kixel-ai/rattle/issues/207)): ✅ implement two-revision contract refinement as a dedicated compiler-owned step (`rattle contract-refine`) directly over elaborated `.contracts` AnTT interfaces with fail-closed `Proved` / `Incompatible` / `Unknown` semantics, bidirectional trait-method equivalence, and `old_req`-guarded guarantee obligations (rejected: synthesizing `.rt` wrappers from `contract-list` text in `snek`; building an independent Rust AnTT evaluator in `snek`; treating AnTT failure/timeout as `Incompatible`; applying one-way function refinement to downstream-implementable public trait methods).

- **1. Offline `.contracts` metadata reader, CLI registration & assumption-matching gate ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L166-L185), [`rattle/compiler/cli/rattle/src/main.rt`](/rattle/compiler/cli/rattle/src/main.rt#L106-L143), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L740-L875), [`rattle/compiler/cli/rattle/src/inputs.rt`](/rattle/compiler/cli/rattle/src/inputs.rt#L170-L296)):**
  - Add `Step::ContractRefine` (`rattle contract-refine`) taking old and new `.contracts` inputs (plus their dependency `.contracts`, `--logic`, `--logic-hashes`, `--checked-logic`, `--axiom`, `--max-proof-steps`, and `--output`), registered in `arguments.rt`'s exhaustive per-step allowlist if [PR `#133`](https://github.com/kixel-ai/rattle/pull/133) has landed (or directly in `Arguments::parse` otherwise so this quest is independently implementable).
  - Extend `.contracts` stored metadata (building on `Inputs::options` at [`inputs.rt:276-296`](/rattle/compiler/cli/rattle/src/inputs.rt#L276-L296) and Quest 1's v2 provenance) to record build target, `--tests`, `--max-type-depth`, `--max-proof-steps`, and accepted `--axiom` sets alongside `--feature`, `--env`, `--edition`, and `--no-debug-assertions`.
  - Implement a dedicated **offline `.contracts` header/metadata reader** for `contract-refine` rather than reusing `read_before` / `Inputs::check` (`proofs.rt:810-828`):
    - Do **not** re-hash working-tree `.rt`/`.antt` source files on disk (which fails whenever `old.contracts` was built from an earlier git revision in the same checkout).
    - Capture header/compiler `SOURCE_HASH`, `KnownLogic` / `--logic-hashes`, target, `--feature`/`--env`/`--edition`/`--no-debug-assertions`/`--tests`, `--max-type-depth`, `--max-proof-steps`, and accepted `--axiom` mismatches as structured data, emitting JSON `Unknown` with explicit `assumption_mismatch` details instead of aborting with unstructured text from `header::check` or `decode`.
    - Keep `Allows.antt` **out** of the upfront assumption-matching gate: per-function effective allowances are checked as monotone refinement obligations in Workstream 3 so tightening `Allows.antt` yields `Proved` and widening yields `Incompatible`.
- **2. Namespaced dual-revision AnTT loading & crate-local type transport ([`rattle/compiler/antt-facade/src/project.rs`](/rattle/compiler/antt-facade/src/project.rs#L195-L245), [`rattle/compiler/proving/prover/src/contracts.rt`](/rattle/compiler/proving/prover/src/contracts.rt#L54-L90), [`rattle/compiler/proving/prover/src/prover.rt`](/rattle/compiler/proving/prover/src/prover.rt#L112-L165)):**
  - Today `antt-facade` has no library-renaming load mode, and `Project::add_head` ([`project.rs:220-237`](/rattle/compiler/antt-facade/src/project.rs#L220-L237)) silently merges duplicate library names into `homes` if two `.contracts` artifacts both export `Rattle.<crate>.contracts`.
  - Add an explicit dual-revision namespacing mechanism in `antt-facade` + `prover`: either implement explicit library-prefix remapping when loading stored `.contracts` interfaces (`add_stored_prefixed`, rewriting `Rattle.<crate>.*` to `Rattle.old_<crate>.*` / `Rattle.new_<crate>.*` while keeping shared dependency libraries untouched and failing closed in `add_head` on any unprefixed library collision), or re-elaborate one revision's contract modules under a distinct crate namespace (`old_<crate>` vs `new_<crate>`).
  - Handle **crate-local nominal type identification** explicitly across the two namespaces:
    - Shared dependency types (primitives, `core`/`alloc`/`std`, unchanged upstream crates) live in shared dependency interfaces and are definitionally identical across `Old` and `New`.
    - For crate-local nominal structs/enums whose public/structural representation (fields, variants, `Model::Value`, ghost fields) is unchanged between revisions, synthesize an explicit structural transport `transport_T : Old.T → New.T` (and inverse `Old.T ← New.T` for bidirectional trait checks) in the refinement module to align signatures across namespaces.
    - Whenever a crate-local type's structural layout, private-field visibility, `Model`, or `Owns` definition changes in a way the transport cannot mechanically bridge, fail closed to `Unknown(UnalignedLocalType)` (never silently conflating distinct nominal types).
- **3. Sound refinement obligations for functions, traits & per-function allowances ([`rattle/compiler/proving/statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt#L400-L650), [`rattle/compiler/proving/statements/src/clauses.rt`](/rattle/compiler/proving/statements/src/clauses.rt#L17-L115), [`rattle/compiler/proving/statements/README.md`](/rattle/compiler/proving/statements/README.md#L13-L215)):**
  - Align exported public API items by canonical path and check structural compatibility first (item presence/export status, `async`/`unsafe`/`const`/`extern` ABI, generics/bounds, parameter/return types, effective `Model`/`Owns`/ghost-field compatibility).
  - **Concrete exported functions and impl methods (one-way refinement):** for each structurally aligned function, generate and check per-obligation AnTT goals directly on elaborated contract terms:
    - **Preconditions:** `old_req ⇒ new_req` (plain `requires`, plus `requires*` separation-logic frames where structurally aligned).
    - **Postconditions & termination/panic guarantees (all guarded by `old_req` per [`statements/README.md:13`](/rattle/compiler/proving/statements/README.md#L13)):** `old_req ∧ new_ens ⇒ old_ens` (plain `ensures`, plus `ensures*` frames where aligned), `old_req ∧ old_total_if ⇒ new_total_if` (accounting for effective `total` marks), and `old_req ∧ new_panics_only_if ⇒ old_panics_only_if` (accounting for effective `never_panics` marks).
    - **Per-function confinement, `Allows.antt`, IO & async cancellation monotonicity:** compare each aligned **exported function's effective allowance** (`new_unconfined ⇒ old_unconfined` and new effective allowance subsumed by old effective allowance, ignoring `Allows.antt` entries that cover only private modules/items), plus (where structurally aligned) `requires io` / `always io` / `ensures io` and `async fn` `canceled` clause refinement.
  - **Downstream-implementable public traits (bidirectional invariant check):** because downstream crates implement public traits and inherit the trait's clauses ([`statements/README.md:205`](/rattle/compiler/proving/statements/README.md#L205)):
    - Treat adding a new required trait method, adding a new required ghost member or associated type without a default, or adding a supertrait bound as **`Incompatible`**.
    - For existing methods on public traits that external crates can implement, require **bidirectional equivalence** (`old_req ⇔ new_req`, `old_req ⇒ (new_ens ⇔ old_ens)`, and bidirectional `total_if`/`panics_only_if` under `old_req`). Because required trait methods without starred clauses get no contract definition of their own (`is_only_declared` at [`statements/src/functions.rt:638-646`](/rattle/compiler/proving/statements/src/functions.rt#L638-L646)), either elaborate their method clauses explicitly for the check or fail closed to `Unknown(UnsupportedTraitMethod)` — never emit `Proved` on an unelaborated required trait method.
  - Keep the entire check strictly outside executable `rattle verdict` / `IsCompiledFrom` TCB: no `.theorem` file is modified and zero axioms are introduced.
- **4. Sound 3-way verdict rule (`Proved` / `Incompatible` / `Unknown`) & JSON output:**
  - Emit a versioned, machine-readable JSON document reporting crate-level and per-item/per-obligation verdicts under a strict sound 3-way lattice:
    - **`Proved`:** Trusted assumptions match, every exported item and public trait surface is structurally compatible (including no newly added required trait methods/ghost members), and AnTT mechanically checked every refinement/equivalence obligation.
    - **`Incompatible`:** Emitted ONLY when incompatibility is mechanically established — removed or unexported public item, newly added required method/ghost member/supertrait on a public trait, incompatible signature/ABI/`unsafe`/`async`/`const`/mark change, exported-function confinement or effective-allowance widening, or an AnTT-proved negation / counterexample satisfying `old_req` that witnesses a violated obligation.
    - **`Unknown`:** Mandatory fail-closed verdict whenever AnTT fails to prove an implication/equivalence (timeout, `--max-proof-steps` exhaustion, tactic refusal), trusted assumptions mismatch, a crate-local type's `Model`/`Owns`/ghost representation cannot be transported, or an unsupported clause/trait-method shape is encountered. **AnTT failing to prove an obligation MUST NEVER emit `Incompatible`.**
  - Document the CLI interface and JSON verdict schema in [`rattle/docs/CONTRACTS-JSON.md`](/rattle/docs/CONTRACTS-JSON.md) and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **5. Negative tests, fixtures & bootstrap migration gate:**
  - Add integration tests under `rattle/tests/prover/` covering:
    - Valid precondition weakening + postcondition/`total_if`/`panics_only_if`/exported-function `Allows.antt` strengthening (including a crate-local struct parameter transported across revisions, and a private-only `Allows.antt` module addition) -> `Proved`.
    - `old_req`-guarded panic refinement (`#[never_panics] requires { n < 10 }` -> `requires { n < 10 } panics_only_if { 10 ≤ n }`) -> `Proved` (never false `Incompatible`).
    - Public trait breaking changes: strengthening `ensures` on an existing public trait method (violating bidirectional equivalence) and adding a new required trait method or ghost member -> `Incompatible` (or `Unknown` for unelaborated required methods, never `Proved`).
    - Spec-only breaking edits inside `specs/*.antt` with identical `.rt` headers -> `Incompatible` (if negation proved under `old_req`) or `Unknown` (never false `Proved`).
    - Removed exported function, signature mismatch, exported-function confinement/allowance widening, or AnTT-proved counterexample satisfying `old_req` -> `Incompatible`.
    - Cross-revision checkout simulation (modifying `src/lib.rt` on disk after building `old.contracts`, then running `contract-refine` against `new.contracts`) verifying the offline reader succeeds without triggering `Inputs::check` stale-source errors.
    - Unsupported clause shapes (unaligned custom `spec`, starred/`io` mismatch), mismatched trusted assumptions (`--feature`, `--logic-hashes`, `--axiom`, `--tests`, `--max-proof-steps`, compiler `SOURCE_HASH`), and tight `--max-proof-steps` solver exhaustion -> strictly `Unknown` JSON (never `Incompatible`, never `Proved`, never unstructured error exit on assumption mismatch).
  - **Bootstrap migration gate ([`AGENTS.md`](/AGENTS.md)):** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document the new CLI step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), and pass `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or unproved modules.

## Required

- [Upgrade contract-list to v2 public-contract closure and emit structured weak-contract Unknown outcomes](/quest/m2/contract-list-v2-closure-and-weak-unknown.md)

## Closes

- [#207](https://github.com/kixel-ai/rattle/issues/207)

## Related

- [Add opt-in functional and partial contract uniqueness checks (--tight / --keep)](/quest/m2/opt-in-contract-uniqueness-check.md) - parallel single-crate uniqueness check over elaborated AnTT contracts (kept parallel so `snek#839` refinement does not wait on optional `--tight`/`--keep`)
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - [PR `#133`](https://github.com/kixel-ai/rattle/pull/133) establishes the exhaustive per-step option allowlist in `arguments.rt` (coordinate if landed first; this quest remains implementable either way)
- https://github.com/kixel-ai/snek/issues/838 - `snek audit --against <ref> --prove` consumer
- https://github.com/kixel-ai/snek/issues/839 - contract-aware `snek-semver` consumer

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` changed) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
