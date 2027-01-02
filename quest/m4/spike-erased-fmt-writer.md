# [S] Prove ErasedWriter's Owns, totality, and effect design

## Goal

Prove a concrete erased `fmt::Write` wrapper, `ErasedWriter` (`unsafe impl Owns`), in [`rattle/tests/programs/erased_writer/`](/rattle/tests/programs/erased_writer/). It breaks the `Write ↔ Formatter` cycle and keeps the writer's `failed`, `written`, totality, panic-freedom and `Allows.antt` budget. Record its signature, invariant and discipline in [`/quest/m4/stream-display-and-debug-into-writers.md`](/quest/m4/stream-display-and-debug-into-writers.md)'s Plan, with zero new axioms and zero `unproved` modules.

Non-goals: editing `rattle/library/std/**`, deleting `GATHERED_BYTES` or `Write::string_for_fmt`, or migrating `std`'s or the compiler's impls.

## Plan

Decided 2026-12-30 (maintainer, `/quest-import`): ✅ settle `ErasedWriter` in a standalone crate before the atomic `[L]` migration, keeping `Display::fmt_to` as a zero-allocation default (rejected: landing an unused `ErasedWriter` in `std` ahead of `Formatter`; making `fmt` generic over `W: Write`; dropping `#183`; deleting `Display::fmt_to`).

The first half is done: the lemmas for a writer that may fail, a panic-free hidden writer within a budget, and O(1) nesting. The follow-up's Plan lists that, and the claims that are refused today. What remains:

- **Carry `failed` and `written`.** A `dyn` in a field has only its trait's default ghost members, so `ErasedWriter` needs its own model and a proof by hand. Start from [`MutDyn`](/rattle/library/core/src/object.rt#L101-L125), [`UnknownMut`](/rattle/library/core/src/any/unknown.rt#L40-L67) and [`File`](/rattle/library/third_party/rust/std/src/fs/file.rt#L47-L53). When the wrapper ends, `fmt_to` has to learn what the writer holds, which a hidden `&mut`'s last value doesn't say by itself.
- **Use what [#224](https://github.com/kixel-ai/rattle/issues/224) adds** for marks and budgets that depend on the writer. It decides what the invariant has to hold, so don't prove one before it lands.
- **Cover all five writers and an abstract `W: Write`:** `String`, `Capped`, `Bracketing`, `ToOutput` (`#[unconfined]`, and may block) and `Silent`. `#[total] fn fmt_to<W: Write>` has to hide `W`, and call a `fmt` that is `#[total]` for a writer that ends.
- **Keep each writer's budget:** `no_more` for `Capped`, `allocations` for `String`, and for a writer like `Printer` `calls_named [ "write" ]` beside its `#[unconfined]`, as [`Allows.antt`](/rattle/library/std/specs/Allows.antt#L243) has it. The prototype has no writer with such a budget yet, so add one. An unconfined one like `AsText`'s `W` stays unlimited.
- Turn each case of [`variants.sh`](/rattle/tests/programs/erased_writer/variants.sh) that now proves into code of the crate.

## Waiting

- kixel-ai/rattle: issue `#224` closed, so that code can keep its marks when it writes to a hidden writer (verify via `gh issue view -R kixel-ai/rattle 224 --json state --jq .state` returning `CLOSED`)

## Related

- [#183](https://github.com/kixel-ai/rattle/issues/183) - parent issue, closed by [`/quest/m4/stream-display-and-debug-into-writers.md`](/quest/m4/stream-display-and-debug-into-writers.md)

## Hosts

- linux
- x86_64 - proves `//tests/programs/erased_writer/...` and the `erased` cases of `//tests/programs:variants_test`
