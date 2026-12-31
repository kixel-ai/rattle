# [M] Give core::sync::atomic::fence a proved synchronizes-with contract for Relaxed pairs

## Goal

Give [`core::sync::atomic::fence`](/rattle/library/core/src/sync/atomic.rt#L25-L30) a sound, proof-gated contract over Rattle's fence separation-logic rules in [`rattle/logic/sep/src/Operations/Atomics.antt`](/rattle/logic/sep/src/Operations/Atomics.antt#L89-L255) (`fenced_objective` and `fence_rule` already on `main`, plus PR `#56`'s `OrderedAccessor` and `unfenced_rule false`) and [`rattle/logic/ownership/src/Atom.antt:76,123`](/rattle/logic/ownership/src/Atom.antt#L76-L123) (`is_fenced`), together with an objective-resource `Relaxed` (`order == 0`) hand-off row, so verified programs can prove standard message-passing patterns (`Relaxed` accesses synchronized via `fence(Release)` / `fence(Acquire)` / `fence(SeqCst)`) in native-`.rt` proof tests under [`rattle/library/core/tests/threads/`](/rattle/library/core/tests/threads/) without MIR/logic changes, memory-model weakening, or new axioms.

Non-goals: weakening `Ordering::Relaxed` itself (owned by [`/quest/m2/relaxed-atomics-and-direct-rmw.md`](/quest/m2/relaxed-atomics-and-direct-rmw.md), open PR `#56`), modifying MIR or separation-logic rules (already present in `Atomics.antt` after PR `#56` and `Atom.antt`), or assigning an unsound broad contract to `fence` that admits no-op `fence(Ordering::Relaxed)`, orders unrelated atomics, or allows a load that did not observe the publishing store to transfer facts.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#114`): ✅ plan `#114` in `m2` gated (`## Required`) on `/quest/m2/relaxed-atomics-and-direct-rmw.md` (PR `#56`), treating it as a proof-gated memory-model contract verified by positive and negative litmus tests (rejected: leaving fence synchronization permanently unproved after PR `#56`; giving `fence` a loose contract that transfers facts without proving a synchronizes-with / read-from edge).

Decided 2026-12-29 (triage, `/quest-import` `#114`): ✅ correct the logic citations to [`rattle/logic/sep/src/Operations/Atomics.antt`](/rattle/logic/sep/src/Operations/Atomics.antt#L89-L255) (`fenced_objective`, `fence_rule` on `main`, and PR `#56`'s `OrderedAccessor` / `unfenced_rule false`) and [`rattle/logic/ownership/src/Atom.antt:76,123`](/rattle/logic/ownership/src/Atom.antt#L76-L123) (`is_fenced`, already imported in [`rattle/library/core/specs/Threads/AtomicWord.antt:15,115`](/rattle/library/core/specs/Threads/AtomicWord.antt#L15-L115)) rather than [`rattle/logic/sep/src/Operations/SeqCst.antt`](/rattle/logic/sep/src/Operations/SeqCst.antt) (which only holds `seq_cst_rule`, `keeping_fenced`, and `nothing_fenced`), confirming zero MIR or separation-logic edits are required, gating the `fence` row strictly on `0 < order` so no-op `fence(Ordering::Relaxed)` is excluded, and adding a native-`.rt` proof crate under `rattle/library/core/tests/threads/` alongside PR `#56`'s `#![dialect(Rust)]` `fences.rt` harness.

- **Prerequisite:**
  - Wait for [`/quest/m2/relaxed-atomics-and-direct-rmw.md`](/quest/m2/relaxed-atomics-and-direct-rmw.md) (PR `#56`), which weakens `Ordering::Relaxed` to true monotonic semantics and lowers `fence` to MIR's fence primitive.
- **Ground on existing `Atomics.antt` and `Atom.antt` rules (zero MIR or separation-logic edits):**
  - [`rattle/logic/sep/src/Operations/Atomics.antt`](/rattle/logic/sep/src/Operations/Atomics.antt#L89-L255) already provides `fenced_objective` (line 89 on `main`) and `fence_rule` (line 247 on `main`), and PR `#56` adds `OrderedAccessor` and `unfenced_rule` (`unfenced_rule false`) alongside them in `Atomics.antt` (note: [`rattle/logic/sep/src/Operations/SeqCst.antt`](/rattle/logic/sep/src/Operations/SeqCst.antt) only defines `seq_cst_rule`, `keeping_fenced`, and `nothing_fenced`).
  - [`rattle/logic/ownership/src/Atom.antt:76,123`](/rattle/logic/ownership/src/Atom.antt#L76-L123) already exposes `is_fenced : View → Atom` (`atom (is_fenced V) = fenced V`), already used in [`rattle/library/core/specs/Threads/AtomicWord.antt:15,115`](/rattle/library/core/specs/Threads/AtomicWord.antt#L15-L115).
- **Specify and prove the narrowest sound contract in `library/core`:**
  - Define a `fence` row in [`rattle/library/core/specs/Threads/Atomic.antt`](/rattle/library/core/specs/Threads/Atomic.antt) (or a sibling `Fence.antt`) strictly gated on **`0 < order`** so no-op `fence(Ordering::Relaxed)` in [`rattle/library/core/src/sync/atomic.rt:25-30`](/rattle/library/core/src/sync/atomic.rt#L25-L30) is excluded (aligning with `IsFenceOrder` in [`/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md`](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md)).
  - Prove `fence` / `full_fence` in a new `rattle/library/core/proofs/Concurrency/Atomic/Fencing.antt` via `Atomics.fence_rule`.
  - Add an objective-resource `Relaxed` row (`order == 0`) via `Atomics.unfenced_rule false` in [`rattle/library/core/specs/Threads/Atomic.antt`](/rattle/library/core/specs/Threads/Atomic.antt), [`rattle/library/core/proofs/Concurrency/Atomic/Rows.antt`](/rattle/library/core/proofs/Concurrency/Atomic/Rows.antt), [`Invariants.antt`](/rattle/library/core/proofs/Concurrency/Atomic/Invariants.antt), and [`Comparing.antt`](/rattle/library/core/proofs/Concurrency/Atomic/Comparing.antt), tying the released view strictly to the publishing store observed by the `Relaxed` load.
  - Update [`rattle/library/core/README.md`](/rattle/library/core/README.md).
- **Build positive & negative native-`.rt` litmus proof tests:**
  - Because PR `#56`'s `rattle/tests/library/threads/fences.rt` uses `#![dialect(Rust)]` and `fn(&AtomicU32)` function pointers inside `std::thread::scope`, add a native-`.rt` proof crate under [`rattle/library/core/tests/threads/`](/rattle/library/core/tests/threads/) (matching `claim`, `handoff`, `mailbox`, `ring`) covering positive and negative litmus cases (and convert/prove `fences.rt` or keep the dialect runtime harness alongside it):
    1. Positive message passing: write `cargo`, `fence(Release)`, `flag.store(1, Relaxed)` -> `if flag.load(Relaxed) == 1 { fence(Acquire); read cargo }`.
    2. Multiple flags / one fence hand-off.
    3. Negative case: `Relaxed` load reads an older value (must NOT transfer `cargo` fact).
    4. Negative case: `fence` placed *before* the `Relaxed` load or *after* the `Relaxed` store, or `fence(Relaxed)` (must NOT prove).
    5. Negative case: unrelated atomic flag without a read-from edge (must NOT prove).
- **Verification & bootstrap:**
  - Confirm all positive litmus tests prove and execute cleanly, and all negative litmus tests are rejected by the prover.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test` (`reference-check`, `rattle-proofs`) confirming `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Required

- [Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics](/quest/m2/relaxed-atomics-and-direct-rmw.md) - PR `#56` introduces weakened `Relaxed` semantics and MIR fence lowering that this contract builds on

## Closes

- [#114](https://github.com/kixel-ai/rattle/issues/114)

## Related

- [Reject non-literal invalid atomic orderings and fix transmute, drain, RandomState, and unproved stdlib traps](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md) - adds `IsFenceOrder` rejection for non-literal `fence(Relaxed)`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
