# [M] Replace quadratic/unary-spine logic structures and exponential lemma cuts in kernel-reduced proofs

## Goal

Eliminate the algorithmic blowups running **inside AnTT's kernel reducer (`refl`)** across `rattle/logic/` and `rattle/compiler/proving/proof-terms/`: today (1) [`rattle/logic/typing/src/Loans.antt:75-100`](/rattle/logic/typing/src/Loans.antt#L75-L100) encodes struct fields and enum variants as a unary right-spine linked list (`in_variant`/`with_variant` walking `suc k` down `right`, $O(F)$ rebuild per access on 40–50 field structs), (2) [`Loans.antt:190-194,209-214`](/rattle/logic/typing/src/Loans.antt#L190-L214) runs `is_whole_behind` and `is_settled` in **$O(D^2)$** (re-traversing every `c` subtree with `any_of` at every recursive node), (3) [`rattle/logic/typing/src/Context.antt:96-102`](/rattle/logic/typing/src/Context.antt#L96-L102) (`Variables = List (ℕ × Holding)`), [`Loans.antt:229-235`](/rattle/logic/typing/src/Loans.antt#L229-L235) (`has_key`, `is_live_key`), and [`rattle/logic/checker/src/Checking.antt:155-185`](/rattle/logic/checker/src/Checking.antt#L155-L185) (`may_cross` $O(|types|^2)$, `only_of_types` $O(|vars| \cdot |types|)$) run linear and quadratic list scans inside kernel `refl` (forcing MIR checking to slice every `BYTES_IN_A_PART = 150_000` bytes because 150 KiB burns ~12.5M kernel steps ≈ **83 steps/byte**!), and (4) [`rattle/compiler/proving/proof-terms/src/certificate/cuts.rt:18-23`](/rattle/compiler/proving/proof-terms/src/certificate/cuts.rt#L18-L23) patches $2^k$ variable-model duplication (*"the variable's new model names its old one twice"*) with hard caps (`STEPS_PER_LEMMA = 16`, `CHANGES_PER_LEMMA = 8`, `EXTRA_STEPS_PER_DROP = 3`).

Hardware-limit target: reduce kernel steps per MIR byte on `typing`/`theorem` by **≥3–10×** on large crates (`//library/core`, `//library/std`, `//compiler/proving/proof-terms`, `//compiler/backend/codegen/optimizing/passes/simplify`) by replacing $O(F)$ → $O(\log F)$, $O(D^2)$ → $O(D)$, $O(|types|^2)$ → $O(|types| \log |types|)$, and $2^k$ → $O(k)$ sharing — with zero new axioms and ≥5 alternating A/B `quest gate` trials keeping only measured wins.

Non-goals: weakening any borrow-checker, lifetime, or separation-logic soundness theorem in `rattle/logic/`, disabling `refl` certificate checking, or adding new axioms to `rattle/logic/`.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` root-cause physics audit): ✅ fix the asymptotic complexity of `rattle/logic/` reflective checkers and `cuts.rt` variable-model sharing inside the kernel rather than raising `--max-proof-steps` or shrinking slice caps (rejected: keeping unary spines, $O(D^2)$/`O(|types|^2)` scans, and $2^k$ lemma amplification behind `STEPS_PER_LEMMA = 16` and `BYTES_IN_A_PART = 150_000` crutches).

- **Step 0 — Kernel-step profile (`antt report` Look 0/1/2) & repeatable harness:**
  - Profile `//library/core`, `//library/std`, `//compiler/proving/proof-terms`, and `//compiler/backend/codegen/optimizing/passes/simplify` using `antt report` / `--timings` to quantify exact kernel steps (`K`), elaboration steps (`E`), wall time, and peak charged bytes spent in: (a) `Loans.antt` (`in_variant`/`with_variant`/`is_whole_behind`/`is_settled`/`has_key`), (b) `Context.antt` (`variable_in`/`all_but`), (c) `Checking.antt` (`may_cross`/`only_of_types`/`has_parts_among`), and (d) cut lemmas in `certificate/cuts.rt`.
  - Freeze a repeatable harness emitting kernel steps, wall time, CPU-seconds, peak RSS, and proof-verdict equivalence across ≥5 alternating A/B `quest gate` trials.
- **1. Collapse $O(D^2)$ tree predicates in [`rattle/logic/typing/src/Loans.antt:190-214`](/rattle/logic/typing/src/Loans.antt#L190-L214):**
  - Rewrite `is_whole_behind` and `is_settled` as single-pass $O(D)$ structural recursions carrying a boolean/ancestor-mark flag (`behind_forbidden` / `above_guarded`) instead of re-invoking `any_of true [ a_move, a_break ] c` at every internal node, and prove equivalence with the specification lemmas (`IsWholeBehind`, `IsSettled`).
- **2. Replace unary right-spine field/variant indexing with $O(\log F)$ balanced/radix indexing in [`rattle/logic/typing/src/Loans.antt:69-100`](/rattle/logic/typing/src/Loans.antt#L69-L100):**
  - Replace `in_variant`/`with_variant` unary `suc k` chain traversal with binary-bit / radix-tree path indexing over `ℕ` (or binary-indexed field trees matching existing `Loans` binary `left`/`right` children), cutting updates on 40–50 field structs (`Builder`, `Scratch`) from ~40–50 constructor rebuilds to ~6, and prove all preservation/disjointness lemmas in `rattle/logic/typing/`.
- **3. Replace $O(V)$ and $O(|types|^2)$ linear scans in [`rattle/logic/typing/src/Context.antt:96-102`](/rattle/logic/typing/src/Context.antt#L96-L102), [`Loans.antt:229-235`](/rattle/logic/typing/src/Loans.antt#L229-L235), and [`rattle/logic/checker/src/Checking.antt:155-185`](/rattle/logic/checker/src/Checking.antt#L155-L185):**
  - Replace linear `List (ℕ × Holding)` (`variable_in`, `all_but`) and `List Key` (`has_key`, `is_live_key`, `may_cross`, `only_of_types`) with binary radix tries / sorted balanced maps keyed by `ℕ` (or bit-vector/trie membership sets for `types` in `may_cross`/`only_of_types`), reducing `may_cross` from $O(|types|^2)$ to $O(|types| \log |types|)$ and `only_of_types` from $O(|vars| \cdot |types|)$ to $O(|vars| \log |types|)$ while preserving every soundness proof in `rattle/logic/checker/`.
- **4. Eliminate $2^k$ variable-model duplication in [`rattle/compiler/proving/proof-terms/src/certificate/cuts.rt:18-23`](/rattle/compiler/proving/proof-terms/src/certificate/cuts.rt#L18-L23):**
  - Introduce explicit shared `let`-bindings (or intermediate named state projections) for updated variable models in generated step lemmas so each change references the prior model **once** ($O(k)$) instead of duplicating it twice per change ($2^k$).
  - Verify on `proof-terms`, `simplify`, `core`, and `std` that kernel steps per lemma scale linearly with step count rather than doubling per change/drop.
- **Crutch-retirement triggers:**
  - Re-benchmark optimal chunk sizes for `STEPS_PER_LEMMA` ([`rattle/compiler/limits/src/lib.rt:217`](/rattle/compiler/limits/src/lib.rt#L217)), `CHANGES_PER_LEMMA` / `EXTRA_STEPS_PER_DROP` ([`cuts.rt:20-23`](/rattle/compiler/proving/proof-terms/src/certificate/cuts.rt#L20-L23)), and `BYTES_IN_A_PART` ([`rattle/compiler/proving/prover/src/layouts.rt:38`](/rattle/compiler/proving/prover/src/layouts.rt#L38)); raise or retire artificial cut caps where linear scaling reduces total cut overhead and opened-record chains.
- **Verification:**
  - Zero new axioms in `rattle/logic/` (verify `rattle/reference/mounts/generate.sh --check` and `reference-check`).
  - Run `quest test --tier gate` (with 1-stage O3 or 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` if CLI/limits change) proving all `//library/*`, `//compiler:proved`, and `//compiler:verdicts`.

## Related

- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - complementary PR `#55` shrinking prover term representation and contract deduplication
- [Stream interned proof-term DAGs directly across the Rattle-AnTT boundary](/quest/m2/stream-interned-proof-dags-across-antt-boundary.md) - sibling `m2` quest eliminating FFI term expansion
- [AnTT persistent bytecode, zero-unwind probes, and compact cofibration/hash-consing](/quest/m2/antt-persistent-bytecode-and-zero-unwind-evaluator.md) - accelerates the AnTT VM executing these reflective `rattle/logic/` reductions

## Hosts

- linux
- x86_64 - profiles kernel steps and proving wall time across `core`, `std`, `proof-terms`, and `simplify`, verifies `reference-check`, and runs `quest test --tier gate`
