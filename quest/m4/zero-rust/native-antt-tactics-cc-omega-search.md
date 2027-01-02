# [M] Build native-Rattle antt-tactics-cc-omega-search: cc, omega, search, and arithmetic helpers

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-tactics-cc-omega-search/` replacing [`antt-tactics`](/antt/crates/antt-tactics/Cargo.toml)'s shared arithmetic/logic helpers (`int`, `linear`, `fields`, `iff`, `rules`, plus [`antt/third_party/gcd/crates/antt-tactics/src/int.rs`](/antt/third_party/gcd/crates/antt-tactics/src/int.rs)) and the `cc` (congruence closure), `omega` (linear integer arithmetic over `antt-base::BigNat`), and `search` (bounded backward-chaining) tactics (~22k non-test Rust LOC), verified on goal-level differential fixtures against Rust `antt-tactics` and `rattle/compiler/antt-kernel`.

Non-goals: `grind`/`grind_qf` (owned by [`/quest/m4/zero-rust/native-antt-tactics-grind.md`](/quest/m4/zero-rust/native-antt-tactics-grind.md)), rewriting/reflection tactics (owned in parallel by [`/quest/m4/zero-rust/native-antt-tactics-rewriting.md`](/quest/m4/zero-rust/native-antt-tactics-rewriting.md)), or whole-module elaboration (owned by [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split from `native-antt-tactics-grind.md` and scoped to goal-level fixtures after PR `#247` round-1 review): ✅ split `cc`/`omega`/`search` (~22k Rust LOC) from `grind`/`grind_qf` (~22k Rust LOC) so each is an honest `[M]` quest testable immediately on goal-level fixtures dumped from Rust `antt` without waiting for `antt-elab` (rejected: bundling ~44k Rust LOC of deciders into one `[M]` quest; requiring whole-module elaboration before `antt-elab` exists).

- **1. Shared arithmetic & logic helpers (`int.rt`, `linear.rt`, `fields.rt`, `iff.rt`, `rules.rt`):**
  - Implement signed arbitrary-precision integers & Euclidean GCD over `antt-base::BigNat` (replacing `third_party/gcd/.../int.rs` and `num-bigint`), linear combination normalization, record-field projection lemmas, and biconditional/rule helpers.
- **2. Core decision procedures (`cc.rt`, `omega.rt`, `search.rt`):**
  - Implement `cc` (E-graph / union-find congruence closure with proof-forest reconstruction), `omega` (bounded Fourier-Motzkin / branch-and-bound linear arithmetic emitting kernel-checkable witnesses), and `search` (bounded backward-chaining proof search respecting `only`), all under strict `Result<_, LimitError>` step/node caps.
- **3. Goal-level differential conformance & verification:**
  - Differentially test `cc`, `omega`, and `search` against Rust `antt-tactics` on goal-level `Around` fixtures dumped from Rust `antt` (covering `antt/crates/antt-tactics/tests/` plus representative `omega`/`cc`/`search` goals from `rattle/logic` and `rattle/library`), verifying every emitted proof term passes `rattle/compiler/antt-kernel`. (Whole-module parity runs in [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md).)
  - Prove `//compiler/antt-tactics-cc-omega-search/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-refiner-core: bidirectional typing, Miller unifier, and instance search](/quest/m4/zero-rust/native-antt-refiner-core.md) - provides the `Around` interface, unifier, and value/conversion queries

## Related

- [Build native-Rattle antt-tactics-grind: grind and grind_qf combined deciders](/quest/m4/zero-rust/native-antt-tactics-grind.md) - builds `grind`/`grind_qf` atop the `cc`/`omega`/arithmetic helpers here
- [Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md) - runs whole-module tactic parity over `antt/lib` and `rattle/logic`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-tactics-cc-omega-search/...` and runs goal-level differential `cc`/`omega`/`search` tests
