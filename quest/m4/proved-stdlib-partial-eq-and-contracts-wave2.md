# [M] Port proved PartialEq termination and stdlib contracts wave 2

## Goal

Port the post-PR-`#32` wave of strictly zero-axiom, proved native-`.rt` standard-library contract strengthenings and termination proofs from `rattle-foundation/rattle`, `chigwell/rattlex`, `openrattleorg/rattle`, and `0xSufi/rattle` — notably `PartialEq` `total_if` termination for slices, arrays, `Vec`, and `Box` (unblocking `#[derive(PartialEq)]` on recursive structs containing `Vec`/`Box`), `AsMutSlice` and `CowStr`/`RcStr`/`ArcStr` `BorrowStr` write-back/content contracts, and ~15 additive `core`/`alloc`/`std` method contracts — with zero compiler/logic edits and zero new axioms.

Non-goals: duplicating contracts already landed in PR `#32` (`rattle/library/PORTS.md`), duplicating the planned PR `#32` fixes (`Condvar::wait_timeout_while` clock reads, `Allows.antt` narrowing, and `total_if` on the six inherent collection `extend` methods), duplicating `Allocator`-generic maps/sets/strings (`allocator-generic-maps-and-sets.md`, `allocator-generic-string-and-default-any.md`), or adding Rust-dialect (`.rs`) compatibility code.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2): ✅ bundle the additive post-PR-`#32` proved stdlib contracts and `PartialEq` termination proofs into one zero-compiler-edit `[M]` `m4` quest, updating `rattle/library/PORTS.md` with full Apache-2.0 provenance.

- **`PartialEq` `total_if` termination & allocator decoupling (`rattle-foundation/rattle#1192` & `#1371`, `openrattleorg#8946`, Apache-2.0):**
  - Port `7d9b4349`, `3275fd76`, `24f3295b`, and `bb80a0ee`: add proved `total_if` termination clauses to `PartialEq` for slices, arrays, `Vec`, and `Box`, and drop the unnecessary allocator precondition from `Vec::eq` (unblocking `#[derive(PartialEq)]` on recursive types holding `Vec`/`Box`).
- **Mutable slice & borrowed string contracts (`chigwell/rattlex#281` & `#282`, Apache-2.0):**
  - Port `#281` (`cf5a4b85`): `core::convert::AsMutSlice` `as_mut_gives` relation for arrays, `&mut [T]`, and `&mut S` forwarding (enables proving mutable slice write-back through `AsMutSlice`).
  - Port `#282` (`6bb01d66`): `std` `BorrowStr::has_text` for `CowStr<'_>`, `RcStr`, and `ArcStr` (enables proving `slice::join` output bytes across all string pointer types). Because `BorrowStr` and its `CowStr`/`RcStr`/`ArcStr` impls currently live in [`rattle/library/std/src/lang/rust/borrow.rt`](/rattle/library/std/src/lang/rust/borrow.rt) (which `delete-rust-dialect-and-lang-rust.md` removes, even though native `string/from_str.rt` depends on `BorrowStr` for `join` and `replace`), move `BorrowStr` and its native impls into native `std::borrow` as part of this port so the deletion quest never drops `has_text` or breaks `slice::join`/`str::replace`.
- **Additive proved `core`/`alloc`/`std` contracts (`0xSufi/rattle`, `openrattleorg/rattle`, `rattle-foundation/rattle`, Apache-2.0):**
  - `core` & `alloc`: `Option::inspect` (`0xSufi` `782d71b6`), `Option::take_if` (`openrattleorg#2637`), `Option::{and,or,ok_or}` drop contracts, `Cell::as_slice_of_cells` (`openrattleorg#1806`), signed `NonZero::isolate_{lowest,highest}_one` (`openrattleorg#9044`), `slice::{is_sorted_by,is_sorted_by_key,fill_with}` (`0xSufi` / `openrattleorg#1808`), `array::repeat` & cloned array iterators (`rattle-foundation#1163`, `#1162`), `Vec::{dedup_by,dedup_by_key,pop_if,into_flattened}` (`0xSufi` / `rattle-foundation#1042`), `String::extend` UTF-8 boundary (`rattle-foundation#1189`), `LinkedList::extract_if` (`rattle-foundation#1198`), and allocator-generic `Vec` impls (`openrattleorg` `cb1ada22`, `7ff20cdf`).
  - `std`: `io::read` limited to own fd (`rattle-foundation#1077`, `89235d76`), `Path::file_prefix`, and `Entry` loan write-back regression proof (`rattle-foundation#1418`).
- **Provenance & verification:**
  - Record every ported contract's Apache-2.0 provenance (source repo, PR/commit SHA, original author) in `rattle/library/PORTS.md` and commit messages.
  - Add negative refusal tests alongside positive caller tests (following `0xSufi` `63ee8e45`) confirming weakened assumptions are rejected.
  - Run `quest test --tier pr` and `quest test --tier gate` proving all `//library/*` crates, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules.

## Related

- [Port proved heap free-run cache, faster two_way search, library/half, KeyedRefCell, and bit-rotation lemmas](/quest/m4/proved-heap-two-way-and-half.md) - sibling `m4` stdlib perf & primitives quest
- [Alloc & std collection contracts: try_clone, Box/Vec no_effects & limited_to, and BTree/VecDeque Allows.antt](/quest/m1/alloc-std-fallible-and-no-effects-contracts.md) - edits the same `PartialEq::eq` contracts on `Vec` and `Box`; combine the `total_if` clauses with its `limited_to` specs

## Hosts

- linux
- x86_64 - proves `//library/*`, `//compiler:proved`, and `//compiler:verdicts`
