# [M] Keep calls to functions that a library backend replaces in optimized MIR

## Goal

A backend that supplies its own version of some functions, such as the allocator, can name them when it asks for `rattle verdict --mir --mir-opt scalarize`. In the exported MIR, every path that reached their private code through one of them still does. Everything else is optimized as before, and an export that names nothing is unchanged.

Non-goals: changing the default whole-program mode, disabling inlining elsewhere, lowering `unmap_pages` in a library backend, which would mix two allocators, or `--mir-opt` on a verdict with `--axiom`.

## Plan

Decided 2027-01-02 (triage, `/quest-import` `#282`): ✅ a repeatable `--mir-keep PATH` on the verdict, where `PATH` names a function or everything below it, such as `heap::alloc::impl-Allocator-for-Heap` (rejected: hard-coding the allocator, since snek's [`kind_of`](https://github.com/kixel-ai/snek/blob/e5f7f59a8/rattle-lower/src/mono.rs#L501-L530) also replaces hooks and whole crates and only the backend knows its list; marking the heap `#[inline(never)]`, which slows native builds and doesn't stop specialization; a second optimizer mode).

- **Why it breaks:** [`export_optimized_mir`](/rattle/compiler/backend/build/src/lib.rt#L129-L157) optimizes the whole program, so it may inline `Heap::deallocate` into a caller. `heap::alloc::kept::keep` is then called from outside the allocator, and `mir2llvm` refuses its `unmap_pages`.
- **Arguments** ([`arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L546-L585)): refuse `--mir-keep` without `--mir-opt`, and refuse a path that names no function in the program, so that a rename can't turn the protection off silently.
- **Optimizer** ([`passes/optimize/src`](/rattle/compiler/backend/passes/optimize/src/heuristics.rt)): a kept function is never inlined, where `offer` in [`advisor.rt`](/rattle/compiler/backend/passes/optimize/src/heuristics/advisor.rt#L411-L424) already refuses `hint.is_never()`, and never replaced by an instance, as [`plan.rt`](/rattle/compiler/backend/passes/optimize/src/heuristics/plan.rt#L660) and [`passes/specialize.rt`](/rattle/compiler/backend/passes/optimize/src/passes/specialize.rt#L63) pick those. Check the passes that move or merge code across functions too. Its own body may still be optimized. These choices are advice that the proved rewrites don't depend on, so no proof about a rewrite should change.
- **Check the result, and fail closed.** After optimizing, compare what each function outside the kept ones can reach without passing through a kept one. If that gained a function over the source MIR, refuse the export and name the caller and the function. This tests the property itself, so a later pass can't break it unseen.
- **Tests** in [`tests/prover/mir_library.sh`](/rattle/tests/prover/mir_library.sh):
  - A `Vec` that allocates and drops. Without the flag, the optimized export calls a private heap function from outside the allocator, which shows that the test can fail. With it, no such call is left, and a small helper of the program is still inlined.
  - The same for a kept generic function, which must not be specialized.
  - An unknown path and a missing `--mir-opt` are errors. Both exports give the same answer under `interpret --mir`, and an export that keeps nothing is byte-identical to today's.
- **Measure** with snek's harness from [snek #1077](https://github.com/kixel-ai/snek/pull/1077): `moq_track` and `moq_wire` translate, and `wire_simd` and `varint` keep their gains (11.6% and 2.6% fewer cycles on ARM64).
- **Docs:** [`REFERENCE.md`](/rattle/docs/REFERENCE.md#exporting-mir-1) and [`THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), which should say that the theorem covers the program with its own allocator, and not a replacement.
- **Verification:** `quest test --tier pr`. This edits `rattle/compiler/cli/**`, so it also needs the seeded 5-stage bootstrap with stages 4 and 5 identical.

## Closes

- [#282](https://github.com/kixel-ai/rattle/issues/282)

## Related

- [Expand and mechanically verify MIR export metadata (indices, diverging guards, pure ops, slice noalias)](/quest/m2/expand-and-prove-mir-export-metadata.md) - the same export, but its facts and not its optimizer

## Hosts

- linux
- x86_64 - bootstraps, and proves `//compiler:proved`
- aarch64 - reruns snek's ARM64 benchmarks
