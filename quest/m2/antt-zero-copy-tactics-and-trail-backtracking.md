# [M] Eliminate refiner-to-tactic context re-serialization, full-State backtracking clones, and O(F²)/O(N) unification scans

## Goal

Eliminate the allocation, serialization, and quadratic-scan storms inside AnTT's elaborator, refiner, pattern-match compiler, and tactics (`antt-tactics`, `antt-refiner`, `antt-matches`): (1) stop [`antt/crates/antt-tactics/src/task.rs:62-190,360-430`](/antt/crates/antt-tactics/src/task.rs#L360-L430) from serializing the entire local context, open metas, faces, and goal into wire bytes, checking out a separate `antt_values::Worker`, deserializing every node, and **re-evaluating every context entry from scratch** on every tactic call (plus round-tripping every `Outside` callback through byte buffers and repeating 2–3× on advice/raised steps), (2) replace full-`State::clone()` backtracking in `cc` ([`antt/crates/antt-tactics/src/cc.rs:73-96`](/antt/crates/antt-tactics/src/cc.rs#L73-L96), `cc/{means,late,laws}.rs`), `simp` (`Stood` snapshots & `equations`/`opened` clones), `grind` (`matching.rs:285,437` per-branch `it.way` cloning & linear `alike` dedup), `omega`/`simplex` (`BigInt` + `Basis` clones), and `antt-matches` ([`antt/crates/antt-matches/src/split.rs:95-106`](/antt/crates/antt-matches/src/split.rs#L95-L106) `st.copied(s)` per constructor branch) with compact trail-based undo logs and indexed small-int fast paths, and (3) fix quadratic/linear scans in `antt-refiner`: $O(F^2)$ `path_of` `Vec<Name>` comparisons in [`unify/solve.rs:182-194`](/antt/crates/antt-refiner/src/unify/solve.rs#L182-L194), linear `watched`/`jobs` scans in [`wait.rs:1008-1030`](/antt/crates/antt-refiner/src/wait.rs#L1008-L1030), and per-lookup `Vec<Val>` key clones + full `sight_of`/`ends` cache wipes in [`look.rs:991-1047`](/antt/crates/antt-refiner/src/look.rs#L991-L1047).

Hardware-limit target: zero context re-serialization and zero context re-evaluation per tactic call, $O(\text{mutations})$ undo-trail rollback instead of $O(|\text{State}|)$ deep clones in `cc`/`simp`/`matches`, $O(F \log F)$ field-path inversion and $O(1)$ indexed wakeups in `antt-refiner`, and measurable reduction in elaboration CPU (`El::apply` + tactic + match compilation) and peak RSS on `//library/{core,std}` and `//compiler:proved` — verified with ≥5 alternating A/B `quest gate` trials keeping only measured gains.

Non-goals: changing tactic proof power, changing tactic step-limit semantics or determinism (`surface_steps_oracle`), breaking `antt-matches`'s `#![forbid(unsafe_code)]` / generic `Sem` isolation invariant ([`antt/crates/antt-matches/src/lib.rs:4-15`](/antt/crates/antt-matches/src/lib.rs#L4-L15)), or duplicating community `grind` counterexample/DoS ports tracked in [PR `#206`](https://github.com/kixel-ai/rattle/pull/206).

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` root-cause physics audit): ✅ fix the root-cause serialization, deep-clone backtracking, and quadratic unification/lookup storms across `antt-tactics`, `antt-refiner`, and `antt-matches` rather than tuning step/branch/generation caps around them (rejected: accepting full context re-evaluation per tactic call and `State::clone()` backtracking).

- **Step 0 — Elaboration & tactic profile + repeatable hillclimb harness:**
  - Profile `rattle theorem` (`//library/core`, `//library/std`, `//compiler/proving/proof-terms`, `//compiler/backend/codegen/optimizing/passes/simplify`) and `antt/lib/solver/examples` using `perf record` and `antt report` Look 1 to measure exact CPU time, allocation bytes, and step counts in: (a) `antt-tactics/src/task.rs` setup/teardown & `Outside` callbacks, (b) `cc`/`grind`/`simp`/`omega` cloning & allocation, (c) `antt-matches` `split.rs` cloning, and (d) `antt-refiner` `call.rs` (`El::apply`), `unify/solve.rs`, `wait.rs`, and `look.rs`.
  - Freeze a repeatable harness emitting wall time, CPU-seconds, allocation bytes, errors, and identical proof outputs across ≥5 alternating A/B `quest gate` trials.
- **1. Zero-serialization refiner↔tactic execution ([`antt/crates/antt-tactics/src/task.rs:62-190,285-440`](/antt/crates/antt-tactics/src/task.rs#L285-L440), `antt-refiner/src/task/hand.rs`):**
  - Instead of serializing the local context/metas/faces to `task.nodes`, acquiring a second `antt_values::Worker`, deserializing, and re-evaluating every context entry on every tactic invocation, pass a borrowed read-only view (or arena-checkpointed snapshot) of the refiner's already-evaluated `antt_values::Machine` context directly into the tactic engine, and pass `Val`/term handles directly across `Outside` callbacks instead of serializing/deserializing `c::Terms` byte buffers on every callback.
  - Reuse the initialized context across raised-step retries / advice runs instead of re-deserializing and re-evaluating from scratch 2–3×.
- **2. Trail-based undo backtracking in `cc`, `simp`, `grind`, `omega`, and `antt-matches`:**
  - **`cc` ([`antt/crates/antt-tactics/src/cc.rs:73-96`](/antt/crates/antt-tactics/src/cc.rs#L73-L96), `cc/{means,late,laws}.rs`):** Replace `State::clone()` backtracking with an explicit undo trail recording union-find merges, pushed equations, `sides_of` appends, and set insertions so rollback takes $O(\text{changes since mark})$ with zero graph/map cloning.
  - **`grind` ([`grind/matching.rs:254-440`](/antt/crates/antt-tactics/src/grind/matching.rs#L254-L440)) & `simp` (`simp/{rounds,places,loops}.rs`):** Replace per-branch `it.way.clone()` with mutable push/pop undo stack on `way`, replace linear `all.iter().any(|&had| self.alike(had, n))` dedup with a canonical e-class hash set, and replace `Stood` / `equations` / `opened` full clones in `simp` with versioned undo marks.
  - **`omega` / `linear/simplex` (`linear/simplex.rs`):** Use inline `i64`/`i128` fast path (spilling to `BigInt` only on overflow) for simplex pivots and copy-on-write / trail-restored basis state instead of cloning `Basis` and heap-allocating `BigInt`s on every pivot.
  - **`antt-matches` ([`antt/crates/antt-matches/src/split.rs:95-106`](/antt/crates/antt-matches/src/split.rs#L95-L106), `state.rs`):** Replace `st.copied(s)` deep-cloning of `State<T>` into every constructor branch with a scoped trail/rollback on `&mut State<T>` (preserving `#![forbid(unsafe_code)]` and the generic `Sem` trait boundary).
- **3. Fix $O(F^2)$ / $O(N)$ refiner hotspots ([`antt/crates/antt-refiner/src/unify/solve.rs:182-194`](/antt/crates/antt-refiner/src/unify/solve.rs#L182-L194), [`wait.rs:1008-1030`](/antt/crates/antt-refiner/src/wait.rs#L1008-L1030), [`look.rs:991-1047`](/antt/crates/antt-refiner/src/look.rs#L991-L1047)):**
  - Precompute field paths once per projected field in `invert()` and sort/trie-check prefixes in $O(F \log F)$ instead of $O(F^2)$ pairwise `path_of` `Vec<Name>` allocations.
  - Index watched jobs by meta/blocker ID so `run_watched` wakes only affected jobs in $O(\text{affected})$ instead of linearly scanning all `self.w.watched`.
  - Eliminate `found.clone()` `Vec<Val>` allocations on every `answers` lookup in `look.rs:1036` (borrow key slice via custom `Borrow`/raw-entry lookup), and track per-meta dependency edges instead of wiping all of `sight_of` and `ends` whenever any open blank changes ([`look.rs:996-999`](/antt/crates/antt-refiner/src/look.rs#L996-L999)).
- **Crutch-retirement triggers:**
  - Re-profile `grind`/`cc`/`simp`/`omega` step, branch, and restart caps (`MATCHES`, `BRANCHES`, `A_ROUND`, `Stood` restarts) and `drive.rs` multi-pass re-elaboration budgets; tighten or simplify heuristic retry workarounds once trail-based search removes cloning overhead.
- **Verification:**
  - Run full `antt/devloop.sh` (including `surface_steps_oracle`, `incremental_oracle`, `parallel_oracle`, and `antt/lib/solver/examples`), `antt/tools/recursion-audit/audit.sh`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier gate` with zero new axioms.

## Related

- [AnTT persistent bytecode, zero-unwind probes, and compact cofibration/hash-consing](/quest/m2/antt-persistent-bytecode-and-zero-unwind-evaluator.md) - sibling `m2` quest accelerating the `antt-values` machine shared across refiner and tactics
- [PR #206](https://github.com/kixel-ai/rattle/pull/206) - sibling `antt-perf-dos-bounds-and-tools-wave2` porting community `grind` counterexamples and DoS bounds
- [PR #232](https://github.com/kixel-ai/rattle/pull/232) - sibling `split-monolithic-antt-elab-crate` cutting incremental AnTT rebuild times

## Hosts

- linux
- x86_64 - profiles refiner/tactic/match CPU & allocations, runs full `antt/devloop.sh`, `recursion-audit`, `check-static.sh`, and `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh`
