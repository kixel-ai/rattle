# [M] Eliminate non-Any unproved modules in library/core, alloc, and std

## Goal

Prove (or replace/remove unprovable Rust-only escape hatches in) all 5 non-`Any` `unproved` stdlib modules — [`rattle/library/core/src/mem/unproved.rt`](/rattle/library/core/src/mem/unproved.rt), [`rattle/library/core/src/slice/disjoint/unproved.rt`](/rattle/library/core/src/slice/disjoint/unproved.rt), [`rattle/library/alloc/src/alloc/unproved.rt`](/rattle/library/alloc/src/alloc/unproved.rt), [`rattle/library/alloc/src/vec/unproved.rt`](/rattle/library/alloc/src/vec/unproved.rt), and [`rattle/library/std/src/string/unproved.rt`](/rattle/library/std/src/string/unproved.rt) — removing `mem-unproved`, `slice-disjoint-unproved`, `alloc-unproved`, `vec-unproved`, and `string-unproved` from `rattle/library/{core,alloc,std}/BUILD.bazel` with zero new axioms.

Non-goals: proving the 7 dynamic-object `Any`/`Outline`/`Downcast` `unproved` modules or adding the final `//library/...` `unproved` ban (owned by [`/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md`](/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md)), or duplicating PR `#139`'s work on `MaybeUninit::zeroed` / `Box::{new_uninit,new_zeroed,write}` / `Vec::spare_capacity_mut` (build cleanly on top of PR `#139` once merged or absorb cleanly if it lands first).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ burn down all 12 stdlib `unproved` modules to zero in two cleanly partitioned `[M]` `m4` quests (value/slice/string modules first, `Any`/downcast modules + mechanical ban second) so no shipped stdlib crate carries silent verdict-time traps (rejected: keeping the 12 existing `unproved` modules frozen indefinitely).

- **Finish `alloc/src/{alloc,vec}/unproved.rt` and `core/src/mem/unproved.rt`:**
  - Coordinate with open PR `#139` ([`/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md`](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md)), which proves `MaybeUninit::zeroed`, `Box::{new_uninit, new_zeroed, write}`, and `Vec::spare_capacity_mut`.
  - For the remaining items in [`rattle/library/core/src/mem/unproved.rt`](/rattle/library/core/src/mem/unproved.rt) (`MaybeUninit::assume_init_read`, `ManuallyDrop::take`, `ManuallyDrop::drop`), either give them honest proved contracts (e.g. `assume_init_read` constrained to `Copy`/duplicable representation or slot-take ownership; `ManuallyDrop` owning/linear replacement or explicit ghost state) or remove unprovable Rust-compat duplicates that no native `.rt` consumer needs, then delete `mem/unproved.rt`, `alloc/unproved.rt`, and `vec/unproved.rt` and remove their entries from `rattle/library/{core,alloc}/BUILD.bazel`.
- **Prove `RefSlice::align_to` and `MutSlice::align_to_mut` ([`rattle/library/core/src/slice/disjoint/unproved.rt`](/rattle/library/core/src/slice/disjoint/unproved.rt)):**
  - Prove `aligned_run`, `greatest_divisor`, `align_to`, and `align_to_mut` against byte-level slice ownership/representation contracts (`align_of`, `size_of`, disjoint prefix/middle/suffix footprints, and validity preconditions on `U`), move them into proved `core::slice`, delete `disjoint/unproved.rt`, and remove `slice-disjoint-unproved` from [`rattle/library/core/BUILD.bazel:15`](/rattle/library/core/BUILD.bazel#L15).
- **Eliminate `String::as_mut_vec` unproved trap ([`rattle/library/std/src/string/unproved.rt`](/rattle/library/std/src/string/unproved.rt)):**
  - Replace `as_mut_vec` (whose comment notes no contract clause can force a caller to restore valid UTF-8 when a returned `&mut Vec<u8>` ends) with proved `into_bytes` + `from_utf8` and/or a closure-scoped `with_mut_vec` that verifies UTF-8 on return, removing the unproved escape hatch once zero native callers remain, deleting `string/unproved.rt`, and removing `string-unproved` from [`rattle/library/std/BUILD.bazel:16`](/rattle/library/std/BUILD.bazel#L16).
- **Verification:**
  - Add positive and negative proof tests exercising each newly proved stdlib API (`align_to`/`align_to_mut`, `MaybeUninit`/`ManuallyDrop`, `String` byte mutation) in real proved binary verdicts.
  - Rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) if `library/core..std` signatures used by the compiler change, and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Reject non-literal invalid atomic orderings and fix transmute, drain, RandomState, and unproved stdlib traps](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md) - open PR `#139` proves `MaybeUninit::zeroed`, `Box::{new_uninit,new_zeroed,write}`, and `Vec::spare_capacity_mut`
- [Prove stdlib Any/downcast unproved modules and ban unproved in //library](/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md) - finishes the remaining 7 `Any`/downcast modules and adds the mechanical ban

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
