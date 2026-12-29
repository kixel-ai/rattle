# [M] Give core::sync::atomic::fence a proved synchronizes-with contract for Relaxed pairs

## Goal

Give [`core::sync::atomic::fence`](/rattle/library/core/src/sync/atomic.rt#L25-L30) a sound, proof-gated contract over Rattle's existing `SeqCst` fence separation-logic rules ([`rattle/logic/sep/src/Operations/SeqCst.antt`](/rattle/logic/sep/src/Operations/SeqCst.antt)) together with a `Relaxed`-access hand-off row so verified programs can prove standard message-passing patterns (`Relaxed` accesses synchronized via `fence(Release)` / `fence(Acquire)` / `fence(SeqCst)`), proving `rattle/tests/library/threads/fences.rt` (introduced by PR `#56`) without weakening memory-model soundness or adding axioms.

Non-goals: weakening `Ordering::Relaxed` itself (owned by [`/quest/m2/relaxed-atomics-and-direct-rmw.md`](/quest/m2/relaxed-atomics-and-direct-rmw.md), open PR `#56`), assigning an unsound broad contract to `fence` that orders unrelated atomics or allows a load that did not observe the publishing store to transfer facts, or adding non-`SeqCst` fence primitives to MIR unless the existing `SeqCst` fence logic cannot soundly express the contract.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#114`): ✅ plan `#114` in `m2` gated (`## Required`) on `/quest/m2/relaxed-atomics-and-direct-rmw.md` (PR `#56`), treating it as a proof-gated memory-model contract over `logic/sep/src/Operations/SeqCst.antt` verified by positive and negative litmus tests before proving `fences.rt` (rejected: leaving `fences.rt` permanently unproved after PR `#56`; giving `fence` a loose contract that transfers facts without proving a synchronizes-with / read-from edge).

- **Prerequisite:**
  - Wait for [`/quest/m2/relaxed-atomics-and-direct-rmw.md`](/quest/m2/relaxed-atomics-and-direct-rmw.md) (PR `#56`), which weakens `Ordering::Relaxed` to true monotonic semantics and lowers `fence` to MIR's `SeqCst` fence.
- **Verify exact fence semantics and build a litmus suite first:**
  - Inspect PR `#56`'s updated `rattle/logic/sep/src/Operations/SeqCst.antt`, `rattle/logic/sep/src/Operations/Atomics.antt`, and `rattle/library/core/specs/Threads/Atomic.antt` to confirm how MIR's `SeqCst` fence interacts with `Relaxed` reads/writes and views (`fenced`, `Respects`, `published_by`).
  - Build a litmus test suite (run under the MIR interpreter and proof rules, including weak-memory interleavings, not only x86-TSO):
    1. Positive message passing: write `cargo`, `fence(Release)`, `flag.store(1, Relaxed)` -> `if flag.load(Relaxed) == 1 { fence(Acquire); read cargo }`.
    2. Multiple flags / one fence hand-off.
    3. Negative case: `Relaxed` load reads an older value (must NOT transfer `cargo` fact).
    4. Negative case: `fence` placed *before* the `Relaxed` load or *after* the `Relaxed` store (must NOT prove).
    5. Negative case: unrelated atomic flag without a read-from edge (must NOT prove).
- **Specify and prove the narrowest sound contract in `library/core`:**
  - If `logic/sep`'s existing `SeqCst` fence rules soundly represent the synchronizes-with / read-from view hand-off (requiring `IsFenceOrder` matching [`/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md`](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md) so `fence(Relaxed)` is rejected):
    - Add a proved contract for `core::sync::atomic::fence` (`rattle/library/core/src/sync/atomic.rt`) and a `Relaxed`-access hand-off row in `rattle/library/core/specs/Threads/Atomic.antt` / `rattle/library/core/src/sync/atomic/plain.rt` that ties the released view strictly to the publishing store observed by the `Relaxed` load.
    - Prove `rattle/tests/library/threads/fences.rt` (added by PR `#56`, removing its unproved exclusion) and update `rattle/library/core/README.md`.
  - If the existing `SeqCst` fence logic cannot soundly express acquire/release fence synchronization without typed MIR fence modes, stop and document the exact logic gap and proposed MIR fence extension before widening any contract.
- **Verification & bootstrap:**
  - Confirm all positive litmus tests and `fences.rt` prove and execute cleanly, and all negative litmus tests are rejected by the prover.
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
