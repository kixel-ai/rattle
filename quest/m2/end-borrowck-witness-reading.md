# [M] End the borrow check's reading of witnesses on circular impls

## Goal

The borrow check ends on every program, and a program whose impls are circular gets that error instead of a hang. The reading of witnesses in [`rattle/compiler/borrowck`](/rattle/compiler/borrowck/README.md) is shown to end by its own argument, not because another pass refused the program first.

Non-goals: a time limit, a step limit that hides the loop, refusing all generic associated types, or changing what PR `#110`'s circularity check accepts.

## Plan

Decided 2027-01-02 (triage, `/quest-import` `#277`): ✅ a follow-up that requires PR `#110`'s quest, since the error that should be printed comes from that PR's check (rejected: growing `#110`, a reviewed soundness PR; only ordering the passes, since the issue found two hangs that start before any impl's cycle check; a step limit, which masks the loop).

- **Cause:** [`check_declaration`](/rattle/compiler/driver/src/passes.rt#L514-L565) checks each item on its own. A hidden impl, which holds the value of a generic associated type, is its own item, so the refusal of the impl that it belongs to doesn't stop [`check_hidden_impl`](/rattle/third_party/rust/compiler/borrowck/src/families/clauses.rt#L48). That reads the witnesses through the machine in [`regions/terms.rt`](/rattle/compiler/borrowck/src/regions/terms.rt) and [`witnesses/instances.rt`](/rattle/compiler/borrowck/src/witnesses/instances.rt), which goes around the circle forever.
- **Find the loop first.** The issue says that memory stays flat, which suggests that the machine returns to a state it was in, not that it builds ever larger types. Confirm that on the issue's program and on its longer form before choosing the fix, as the two need different arguments.
- **1. End the reading itself:**
  - If states repeat, note which witnesses are being read, by impl, arguments and origins, and refuse a witness that is needed to read itself. Extend the tables that already share parts ([`witnesses/stored.rt`](/rattle/compiler/borrowck/src/witnesses/stored.rt), [`witnesses/evidence.rt`](/rattle/compiler/borrowck/src/witnesses/evidence.rt)) instead of adding another.
  - If types grow, give the reading a measure that the program's own witnesses bound, and say in the README what that measure is.
  - Keep it a loop, as `//compiler/cli/tests/recursion/...` demands. State the argument in `borrowck/README.md`, and prove it in `borrowck/proofs/` where the machine's specs allow.
- **2. Report the cause:** check a hidden impl only if the impl that it belongs to passed `traits::check_item`, so that the user sees the circular impl once and no error that follows from it. Other hidden impls are still checked.
- **Tests** in `compiler/borrowck/tests/` and `compiler/traits/tests/errors/`:
  - The issue's program and its longer form give the circular-impl error, also with `--max-nested-solvers` from 2 to 12.
  - The program without the `Has<Part = u8>` binding still gives that error, and a valid program of the same shape still compiles.
  - Call the borrow check directly on a circular program, so that step 1 is tested without step 2.
  - Rerun the issue's search of 4,000 random programs with unknown families and given witnesses. All of them end. Keep a seeded, bounded version as a test if it runs in seconds.
- **Verification:** `quest test --tier pr`, with no new axiom or `unproved` module. Compare the compile time of `library/core` to `std` before and after, since this is on the path of every witness.

## Closes

- [#277](https://github.com/kixel-ai/rattle/issues/277)

## Required

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - PR `#110` adds the check that refuses these circular impls

## Related

- [Stop borrowck Showing walk from treating unprojected generic adapter witnesses as shown](/quest/m2/borrowck-nested-generic-adapter-witnesses.md) - the other follow-up to PR `#110`, in `regions/unheld.rt`

## Hosts

- linux
- x86_64 - builds `build/rattle-dev` and proves `//compiler/borrowck` and `//compiler/driver`
