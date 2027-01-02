# [M] Let marks and Allows budgets depend on hidden dyn code in wrapper types

## Goal

Let wrapper types holding erased `dyn` code (such as `PlainFormatter<'_>`, `Formatter<'_>` wrapping `ErasedWriter` via `unsafe impl Owns`, and `DebugStruct<'_, '_>`) declare their hidden `dyn` code explicitly (including optional per-method subsets such as `put` without cyclic `hide`) so `#[total]`, `#[never_panics]`, and `Allows.antt` / `limited_to` budgets (`bounds-end`, `bounds-panic`, `keeping_to`, and trait summaries `AlwaysEnds`/`MayPanic`/`MayDo`) depend soundly on that hidden code alongside trait bounds — eliminating the need for a rigid trait `spec` on the erased writer trait so total (`Capped`, `String`), `#[partial] #[never_panics]` (`Printer` with `calls_named ["write"]`), and `#[unconfined]` (`AsText`/`ToOutput`) writers all compose behind one `Formatter<'_>` with zero new axioms ([#224](https://github.com/kixel-ai/rattle/issues/224), Modes 1 and 5).

Non-goals: migrating `rattle/library/std/src/fmt/**` off `String` gathering or deleting `GATHERED_BYTES` (owned by [`/quest/m4/stream-display-and-debug-into-writers.md`](/quest/m4/stream-display-and-debug-into-writers.md) and [`/quest/m4/spike-erased-fmt-writer.md`](/quest/m4/spike-erased-fmt-writer.md)), making `Display::fmt`/`Debug::fmt` generic over `W: Write`, introducing a two-tier `TotalFormatter`/`PartialFormatter`, or assuming tag preservation across arbitrary `&mut Struct` calls without an explicit `ensures`.

## Plan

Decided 2027-01-01 (orchestrator, `/quest-import` `#224`): ✅ add an explicit hidden-code projection hook on `impl Model` / `unsafe impl Owns` (with automatic structural propagation for plain wrapper structs holding `&dyn`/`&mut dyn` or another hidden-code type, following `reads_ends` in `statements/src/data/ends.rt`, and supporting per-method subsets via `CallsEndAt`/`CallsNeverPanicAt`/`CallsAllowAt` from Quest 2), fold projected pre-state `ObjectValue`s into `#[total]`/`#[never_panics]`/`Allows.antt` (`keeping_to`) and constructively conditioned trait summaries (`AlwaysEnds`, `MayPanic`, `MayDo`), and require explicit `ensures` tag preservation (`SameTag f.old f.new`) across `&mut Wrapper` calls rather than unchecked assumption (alternatives rejected: hardcoding the hook to bare `&mut dyn` parameters fails for `Formatter<'_>`, `ErasedWriter`, and `DebugStruct<'_, '_>`; relying only on method-less `CallsEnd` breaks when a trait has a promised `put` beside an unpromised cyclic `hide`; assuming `&mut Wrapper` calls never swap their inner `&mut dyn` field is unsound because a helper taking `&mut Formatter<'_>` can replace `f.out` with a blocking writer; putting a rigid `spec` on the erased writer trait blocks `#[unconfined]` `Printer`/`AsText` (Mode 5); making `Display::fmt` generic over `W: Write` or splitting `TotalFormatter`/`PartialFormatter` breaks every `Display`/`Debug` signature and `dyn Display`).

- **Explicit hidden-code projection on `Model` / `Owns` types and wrapper structs:**
  - Mirroring `reads_ends` in [`rattle/compiler/proving/statements/src/data/ends.rt:1-56`](/rattle/compiler/proving/statements/src/data/ends.rt#L1-L56) and `impl Model` / `unsafe impl Owns` ghost members in [`rattle/compiler/proving/statements/src/data/ownership.rt`](/rattle/compiler/proving/statements/src/data/ownership.rt):
    - Allow a type's `impl Model` or `unsafe impl Owns` to declare a ghost projection `hidden_code : Self-Value → List (ObjectValue × Option (List ℕ))` (or convenience form projecting `ObjectValue` / `List ObjectValue` with `none` = all borrowing methods, or `some [index, ...]` = specific borrowing method slots such as `[put]` on `ErasedFormatter<'_>` / `Formatter<'_>` so sibling cyclic `hide` stays unpromised while `put` is required; e.g., `ErasedWriter` projects `[(self.object, some [write_str_index])]`, and `Formatter<'a, W>` propagates structurally from `W` so `Formatter<'a, String>` projects `[]` and `Formatter<'a, ErasedWriter>` projects `[(self.out.old, ...)]`).
    - For plain structs without a custom `hidden_code` member (such as `PlainFormatter<'a> { out: &'a mut dyn Plain }` and `DebugStruct<'a, 'b> { fmt: &'a mut Formatter<'b>, ... }`), propagate `hidden_code` structurally from fields that are `&dyn`, `&mut dyn`, `&pin mut dyn`, or another type with `hidden_code` (always reading `.old` through mutable references so pre-state clauses never read `.new` prophecy values).
    - Expose a standard spec helper `SameTag` (`left_of a.1 ≡ left_of b.1`, lifted pointwise over projected `ObjectValue`s) so wrapper methods like `Formatter::write_str` and `Display::fmt` can state `ensures { SameTag f.old f.new }` cleanly.
- **Mode 1 — Fold hidden-code parameters into `#[total]`, `#[never_panics]`, `Allows.antt`, and trait summaries:**
  - **Functions and impl methods:** In [`rattle/compiler/proving/descriptions/src/clauses/beside.rt:51-67`](/rattle/compiler/proving/descriptions/src/clauses/beside.rt#L51-L67), [`rattle/compiler/proving/statements/src/functions/guarantees.rt:353-363,496-546`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L353-L546), and [`rattle/compiler/proving/statements/src/functions/conflicts.rt:43-47`](/rattle/compiler/proving/statements/src/functions/conflicts.rt#L43-L47) (cf. [`rattle/compiler/proving/statements/src/error.rt:170-171`](/rattle/compiler/proving/statements/src/error.rt#L170-L171)):
    - Extend `#[total]` (`bounds-end` / `default_guarantee(true)`) so parameters carrying hidden `dyn` code conjoin `HiddenEnds this-call p_i` (`AllOf` of `CallsEnd this-call obj` when the projection is `none`, or `AllOf` of `CallsEndAt idx this-call obj` for each `idx` in `some indices`) alongside trait-bound `AlwaysEnds`.
    - Extend `#[never_panics]` (`bounds-panic` / `default_guarantee(false)`) so parameters carrying hidden `dyn` code disjoin `HiddenMayPanic p_i` (`AnyOf` of `¬ CallsNeverPanic obj`, or `¬ CallsNeverPanicAt idx obj` per projected `idx`) alongside trait-bound `MayPanic`.
    - Extend `Allows.antt` (`panicking_if` / `keeping_to` in [`guarantees.rt:353-363`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L353-L363)) so `keeping_to allowance (bounds ∪ HiddenEffects p_i) panics` automatically includes each projected hidden `dyn`'s promised `Allowance` (`IsWithin (promised_allowance obj)` or `IsWithin (promised_allowance_at idx obj)` from Quests 1 and 2).
    - Keep `conflicts.rt:43-47` rejecting explicit `total_if`/`panics_only_if` on non-`final` trait methods — `Display::fmt` stays unmarked on the trait while each impl uses plain `#[total]` or `#[never_panics]` (and `Allows.antt`), which automatically depends on `f`'s hidden writer.
  - **Constructive trait summaries (`AlwaysEnds`, `MayPanic`, `MayDo`):**
    - In [`rattle/compiler/proving/statements/src/traits.rt:387-455`](/rattle/compiler/proving/statements/src/traits.rt#L387-L455) and [`rattle/compiler/proving/statements/src/functions/allowances.rt:443-495`](/rattle/compiler/proving/statements/src/functions/allowances.rt#L443-L495), condition each trait method's summary on its hidden-code parameters so generic callers like `quote<T: Display, W: Write>` prove constructively with zero excluded middle:
      - `AlwaysEnds`: `∀ args. HiddenEnds this-call args → method-total_if this-call args` (trivially satisfied by `#[total]` impls like `Word::fmt`, refuted by `#[partial]` impls like `Loopy::fmt`).
      - `MayPanic`: `∃ args. (¬ HiddenMayPanic args) × method-allows this-call args panic` (constructively satisfied when `CallsNeverPanic` / `CallsNeverPanicAt` holds via double negation `λ k. k proof`).
      - `MayDo`: `∃ args. (¬ HiddenEffects args op) × IsOther op × method-allows this-call args op`, paired with a constructive `dec_permits : (a : Allowance) (op : Builtin) → Permits a op ⊎ ¬ Permits a op` lemma in [`rattle/logic/statements/src/Proofs/Allowances.antt`](/rattle/logic/statements/src/Proofs/Allowances.antt) so callers split any callee effect into either `HiddenEffects` (discharged by `W`'s `allowance` summary from Quest 2) or `T-Display.MayDo` (discharged by `T`'s allowance).
  - **Prover call-site automation:**
    - In [`rattle/compiler/proving/proof-terms/src/callees/calls/named_bounds.rt:1-122`](/rattle/compiler/proving/proof-terms/src/callees/calls/named_bounds.rt#L1-L122), [`rattle/compiler/proving/proof-terms/src/callees/bounds/defaults.rt`](/rattle/compiler/proving/proof-terms/src/callees/bounds/defaults.rt), and [`rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt`](/rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt), discharge callee `HiddenEnds`, `HiddenMayPanic`, and `HiddenEffects` automatically from the caller's own hidden-code parameters (using Quest 1's `lend_dyn` tag preservation or explicit `SameTag` ensures, and Quest 2's unchanged direct-call `own_depth`) or from a freshly coerced `dyn` tag (including Quest 2's scoped generic bounds `W: Trait` + `never_panics`/`allowance` summaries), while leaving an open goal whenever a `&mut Wrapper` call lacks `SameTag` or replaces the writer.
- **Mode 5 — Replace rigid trait `spec` with per-writer tag promises:**
  - Confirm that removing a rigid `spec` from the erased writer trait (avoiding [`rattle/compiler/proving/statements/src/functions/conflicts.rt:62-69`](/rattle/compiler/proving/statements/src/functions/conflicts.rt#L62-L69) / [`error.rt:184-185`](/rattle/compiler/proving/statements/src/error.rt#L184-L185)) lets one erased trait serve:
    - `Capped` (`#[total] #[never_panics]`, `no_more`),
    - `String` (`#[total] #[never_panics]`, `allocations`),
    - `Printer`-like writers ([`rattle/library/std/src/fmt/printing.rt:121-162`](/rattle/library/std/src/fmt/printing.rt#L121-L162): `#[partial] #[never_panics] #[unconfined]`, `calls_named ["write"]`),
    - `AsText`/`ToOutput` (`#[partial] #[unconfined]`, `unrestricted`),
    - abstract `W: Write` (via Quest 2),
    all through one `Formatter<'_>` and `Display::fmt` / `Debug::fmt` ([`rattle/library/third_party/rust/std/src/fmt.rt:62-112`](/rattle/library/third_party/rust/std/src/fmt.rt#L62-L112), [`rattle/library/std/specs/Allows.antt:213-244`](/rattle/library/std/specs/Allows.antt#L213-L244)).
- **Tests & verification (closing `#224`):**
  - Update and verify every case in `rattle/tests/programs/erased_writer/variants.sh` (landed by PR `#219`) so all 7 failure modes from `#224` prove positively where intended (multiple writes, plain trait clauses, generic `W: Write`, `Allows.antt` budgets, `#[total] fn hide` with `put` projected in `hidden_code`, `#[total]`/`#[never_panics]` `Display::fmt` over `Formatter<'_>` and `ErasedWriter`, and `Printer`-style `#[partial] #[never_panics] #[unconfined]` + `calls_named ["write"]`).
  - Add negative soundness tests verifying:
    1. calling `#[total]` formatting with a blocking (`#[partial]`) writer leaves `-ends` open,
    2. calling `no_more` or `allocations` formatting with an effectful (`calls_named ["write"]` or `unrestricted`) writer leaves `-effects` / `-allowed` open,
    3. calling a helper `fn swap_writer(f: &mut Formatter<'_>)` that replaces `f.out` (or omits `SameTag f.old f.new` in `ensures`) before a second `f.out.put(...)` leaves `-ends` open,
    4. a `#[partial]` `Display` impl fails to satisfy `#[total]` `quote<T: Display, W: Write>` even when `W` is `Capped`,
    5. a panicking writer fails under `#[never_panics]`,
    6. calling an unprojected/unpromised method (`f.out.hide()`) inside `#[total]` `Display::fmt` leaves `-ends` open.
  - Prove `//library/...`, `//compiler:proved`, `//compiler:verdicts`, and `//tests/programs/erased_writer/...` via `quest test --tier gate` with zero new axioms or `unproved` modules.

## Waiting

- kixel-ai/rattle: PR `#219` (`rattle/tests/programs/erased_writer/`) merged to `main` so `variants.sh` and `//tests/programs/erased_writer/...` exist for closing verification (verify via `gh pr view -R kixel-ai/rattle 219 --json state --jq .state` returning `MERGED`)

## Required

- [Carry dyn termination, panic, and allowance promises from generic bounds](/quest/m2/dyn-promises-from-generic-bounds.md) - provides scoped generic-bound `dyn` promises (`W: Write`), trait-witness `never_panics`/`allowance` summaries, and per-method `CallsEndAt`/`CallsNeverPanicAt`/`CallsAllowAt` clauses

## Closes

- [#224](https://github.com/kixel-ai/rattle/issues/224)

## Related

- [#183](https://github.com/kixel-ai/rattle/issues/183) - downstream `std::fmt` streaming migration unblocked once `#224` lands
- [Preserve &mut dyn tags across reborrows, allow plain clauses, and carry effect allowances](/quest/m2/dyn-tag-preservation-clauses-and-budgets.md) - Quest 1 foundation (Modes 2, 4, 6)
- [Spike erased fmt::Write wrapper with Owns, totality, and Allows proofs](/quest/m4/spike-erased-fmt-writer.md) - downstream `ErasedWriter` spike (PR `#219` adds its `## Waiting` on `#224` and lands `rattle/tests/programs/erased_writer/`)
- [Stream Display::fmt and Debug::fmt directly into any writer without String gathering](/quest/m4/stream-display-and-debug-into-writers.md) - downstream `std::fmt` migration (waits on `spike-erased-fmt-writer.md`, which PR `#219` gates on `#224`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle-dev` and proving `//library/...`, `//compiler:proved`, `//compiler:verdicts`, and `//tests/programs/erased_writer/...` require x86-64 Linux
