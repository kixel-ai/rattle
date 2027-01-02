# [M] Prove stdlib Any/downcast unproved modules and ban unproved in //library

## Goal

Prove the remaining 7 `Any`/dynamic-object `unproved` modules across `core`, `alloc`, and `std` — [`rattle/library/core/src/any/outline.rt`](/rattle/library/core/src/any/outline.rt#L36), [`rattle/library/core/src/object.rt`](/rattle/library/core/src/object.rt#L220), [`rattle/library/alloc/src/object/unproved.rt`](/rattle/library/alloc/src/object/unproved.rt), [`rattle/library/std/src/object/unproved.rt`](/rattle/library/std/src/object/unproved.rt), [`rattle/library/std/src/error/unproved.rt`](/rattle/library/std/src/error/unproved.rt), [`rattle/library/std/src/rc/object/counts/unproved.rt`](/rattle/library/std/src/rc/object/counts/unproved.rt), and [`rattle/library/std/src/sync/arc/object/counts/unproved.rt`](/rattle/library/std/src/sync/arc/object/counts/unproved.rt) — remove all remaining `unproved = [...]` entries from `rattle/library/{core,alloc,std}/BUILD.bazel`, and add a mechanical Bazel analysis check forbidding non-empty `unproved` on any `//library/...` crate.

Non-goals: duplicating the 3 non-`Any` `unproved` modules owned by [`/quest/m4/prove-stdlib-mem-slice-string-unproved.md`](/quest/m4/prove-stdlib-mem-slice-string-unproved.md), or adding new axioms to prove type identity.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ prove the shared `any::unproved::is_outline_of` / `object::unproved::address_of_hidden` dynamic-downcasting cluster in `m4`, drive stdlib `unproved` modules from 10 → 0, and enforce `unproved == []` mechanically in `rattle/bazel/rules.bzl` (rejected: leaving `Any`/`Error`/`Box`/`Rc`/`Arc` downcasting unproved permanently).

- **Prove the two root primitives in `core` ([`rattle/library/core/src/any/outline.rt:36`](/rattle/library/core/src/any/outline.rt#L36), [`rattle/library/core/src/object.rt:220`](/rattle/library/core/src/object.rt#L220)):**
  - Model type-outline equality (`Outline::of::<T>() == Outline::of::<U>()` implies type identity for `NotGeneric` types, or a sound MIR/logic type-tag representation in `rattle/logic/`) so `core::any::unproved::is_outline_of<T: NotGeneric>` and `core::object::unproved::address_of_hidden<D>` carry proved zero-axiom contracts instead of living in `mod unproved`.
- **Prove all 5 downstream downcast modules (`alloc` & `std`):**
  - Lift `Box<dyn Any>::downcast` (`alloc/src/object/unproved.rt`), `std::object` downcast helper macros (`std/src/object/unproved.rt`), `Error` `Downcast`/`DowncastRef`/`DowncastMut` (`std/src/error/unproved.rt`), `Rc<dyn Any>::downcast` (`std/src/rc/object/counts/unproved.rt`), and `Arc<dyn Any>::downcast` (`std/src/sync/arc/object/counts/unproved.rt`) onto the proved `core` primitives and delete all 5 `unproved.rt` files.
  - Prove `from_boxed_dyn!` ([`rattle/library/std/src/sync/arc/object/forms.rt`](/rattle/library/std/src/sync/arc/object/forms.rt)), which makes an `Rc` or an `Arc` of a `dyn` from a `Box`. It is in the last two of those files, and no import can gate it, since it implements `From`. Until then, a proved library can call it and only the program's verdict fails.
- **Remove all `unproved` entries and enforce mechanically ([`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl), `rattle/library/{core,alloc,std}/BUILD.bazel`):**
  - Remove `unproved = [...]` from `rattle/library/{core,alloc,std}/BUILD.bazel` (leaving 0 unproved modules across all 7 standard library crates).
  - Add an analysis-time `fail(...)` in [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl) whenever `is_library(ctx)` has a non-empty `unproved` list, turning "no unproved stdlib modules" into a permanent mechanical invariant.
  - Update [`rattle/library/std/README.md:38`](/rattle/library/std/README.md#L38) to reflect zero unproved stdlib modules.
- **Verification & bootstrap:**
  - Add proved verdict tests exercising `Box::<dyn Any>::downcast`, `Rc::<dyn Any>::downcast`, `Arc::<dyn Any>::downcast`, and `Error` downcasting (both hit and miss paths), plus a negative Bazel analysis test confirming `is_library` rejects non-empty `unproved`.
  - Rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Required

- [Eliminate non-Any unproved modules in library/core, alloc, and std](/quest/m4/prove-stdlib-mem-slice-string-unproved.md) - removes the first 3 stdlib `unproved` entries so this quest brings the count to 0 and activates the mechanical `//library/...` ban

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
