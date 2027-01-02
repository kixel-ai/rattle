# [M] Build native-Rattle antt-refiner-core: bidirectional typing, Miller unifier, and instance search

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-refiner-core/` replacing the expression/unification half of [`antt-refiner`](/antt/crates/antt-refiner/Cargo.toml) (~30k non-test LOC): bidirectional type-checking/synthesis, Miller-pattern higher-order unification, constraint postponement & blank-waking, universe-level lower-bound solving (`{ℓ (h ≥ ℓ + 1)}`), implicit argument insertion, `instance`/`instances` resolution, `unfold … in` / `let … in` / `do` / `where`, `cap`/`first_of`, and the tactic-call callback bridge (`Around`), relocating `antt/crates/antt/tests/unifier_rules/` fixtures to `antt/tests/fixtures/unifier_rules/`.

Non-goals: declaration-group elaboration (`data`, `record`, `mutual`, HITs, derived eliminators, value-side match compilation, diagnostic re-runs — owned by [`/quest/m4/zero-rust/native-antt-refiner-decls.md`](/quest/m4/zero-rust/native-antt-refiner-decls.md)), or proving semantic completeness of unification (`antt-kernel` re-checks every term produced).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit): ✅ split `antt-refiner` (~59.4k non-test LOC) into two focused `[M]` crates — core bidirectional typing/unification (`antt-refiner-core`) and declaration-group/match lowering (`antt-refiner-decls`) — applying the Wave-0 calibration rule to further split instance search from unification if projected native-Rattle size exceeds ~10k LOC (rejected: porting all 59k LOC of `antt-refiner` in one `[L]` quest).

- **1. Bidirectional elaboration & Miller-pattern unifier (`bidir.rt`, `unify.rt`, `postpone.rt`):**
  - Port bidirectional check/infer rules for `Π`/`λ`, records/projections/updates, extension types/paths/systems, `let`/`where`/`do`, coercions/annotations, explicit hole capture (printing goal + local context), and Miller-pattern unification with constraint postponement woken when target blanks are solved.
  - Enforce deterministic blank-solving order and fail-closed refusal on undetermined implicits (`ImplicitNotDetermined`) and unsolved constraints (preserving all `m2` soundness fixes from `antt-fail-closed-tactics-and-patterns.md` and `antt-elaborator-axiom-soundness.md`).
- **2. Level constraints, instance search, and `Around` tactic hook (`levels.rt`, `instances.rt`, `around.rt`):**
  - Implement prenex universe-level constraint solving, deterministic `instance` / named `instances` search with cycle/depth bounds (`Result<_, LimitError>`), and the `Around` callback interface through which `antt-tactics-*` queries types/conversion/local hypotheses.
- **3. Relocate fixtures, differential conformance & verification:**
  - Move `antt/crates/antt/tests/unifier_rules/` to `antt/tests/fixtures/unifier_rules/` (updating Rust `antt`'s test path so both suites share the same fixtures).
  - Differentially test expression refinement, unification, level bounds, and instance resolution against Rust `antt-refiner` on expression/unification fixtures (including `smalltt` metavariable scaling guards and negative refusal codes).
  - Prove `//compiler/antt-refiner-core/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-ast-fixity and tree IR: AST, mixfix parsing, and antt-tree](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md) - provides declaration-group tree IR and `Looks`/`Around` interfaces
- [Build native-Rattle antt-values: NbE evaluator with blanks, conversion, and wire emission](/quest/m4/zero-rust/native-antt-values.md) - provides NbE evaluation, blanks, conversion, and read-back

## Related

- [Build native-Rattle antt-refiner-decls: declaration groups, derived eliminators, and match lowering](/quest/m4/zero-rust/native-antt-refiner-decls.md) - second half of `antt-refiner`
- [Build native-Rattle antt-tactics-rewriting: tactic engine, rw, simp, grw, assumption, hlevel, and reify](/quest/m4/zero-rust/native-antt-tactics-rewriting.md) - unblocked in parallel once `antt-refiner-core` lands

## Hosts

- linux
- x86_64 - proves `//compiler/antt-refiner-core/...` and runs differential unification/refinement tests
