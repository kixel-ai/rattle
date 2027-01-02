# [M] Close const-eval UnsafeCell/repeat, long-pattern, and borrowck/dropck soundness holes

## Goal

Close concrete untracked compiler soundness and silent-miscompilation holes across `rattle/compiler/{interpreter,driver,elaborate,borrowck,proving,typeck}` outside PR `#46` and PR `#110`: `MaybeUninit` `UnsafeCell` bypass and overwritable dangling `[&local; 0]` detection in const-eval, double-tested long `|` patterns with bindings, associated-type lifetime loss through intermediate impls in `borrowck`, mechanical `#[may_dangle]` dropck enforcement, `const`-eval calls to `unproved` functions, and `Copy`/`move` closure miscompilations.

Non-goals: duplicating [`/quest/m2/compiler-contract-and-tcb-soundness.md`](/quest/m2/compiler-contract-and-tcb-soundness.md) (PR `#46`), [`/quest/m2/close-frontend-lexer-and-borrowck-soundness.md`](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) (PR `#110`, which covers `roles.rt`, circular assoc bounds, unsized impls, and comment lexers), or Rust-dialect (`.rs`) compatibility fixes.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ close the remaining concrete untracked const-eval, pattern-elaboration, borrowck, and dropck soundness holes in one parallel `[M]` `m2` quest alongside PR `#46` and PR `#110` (rejected: leaving const-eval `UnsafeCell`/`[&local; 0]` bypasses and double-tested `|` patterns unfixed; splitting tiny interpreter/elaborate fixes into 4 separate compiler bootstrap waves).

- **1. Fix const-eval `UnsafeCell` detection on `MaybeUninit` / `Value::AnyBytes` ([`rattle/compiler/interpreter/src/machine/statics.rt:56-64,152-160`](/rattle/compiler/interpreter/src/machine/statics.rt#L56-L64), [`rattle/compiler/interpreter/src/machine/freeze.rt:168-174`](/rattle/compiler/interpreter/src/machine/freeze.rt#L168-L174), [`rattle/compiler/driver/src/evaluate.rt:614-631`](/rattle/compiler/driver/src/evaluate.rt#L614-L631)):**
  - Today `has_part(&item, UnsafeCell)` and `last_has_cell` scan `item.initial.parts()` for `Constant::Aggregate` nodes of `UnsafeCell`, which intentionally preserves inactive enum variants like `const NONE: Option<Cell<u8>> = None` (pinned by `fresh_cells` and documented in [`rattle/tests/language/README.md:28`](/rattle/tests/language/README.md#L28)), but misses `MaybeUninit::uninit()` (frozen as `Constant::Scalar(ty, 0)` from `Value::AnyBytes`)—allowing `const` evaluation to read a writable `static S: MaybeUninit<AtomicU32> = MaybeUninit::uninit()`, cache it in `self.lazy.kept`, and omit `Initializer::AtEachUse`.
  - Keep the value-based scan for active enum variants (so `const NONE: Option<Cell<u8>> = None` and `static S: Option<AtomicU32> = None` keep their documented behavior), and check the inner type whenever the scan hits `MaybeUninit` / `Value::AnyBytes` (or other opaque/hidden storage) so a `MaybeUninit` whose type contains an `UnsafeCell` counts as holding a cell. Also block non-scalar constants from reading writable statics through raw pointers (`statics.rt:152-160`).
- **2. Fix dangling `[&local; 0]` `omits_temporary` bypass ([`rattle/compiler/interpreter/src/denotation/intrinsics.rt:285-290`](/rattle/compiler/interpreter/src/denotation/intrinsics.rt#L285-L290), [`rattle/compiler/interpreter/src/machine.rt:144-150`](/rattle/compiler/interpreter/src/machine.rt#L144-L150)):**
  - Today `self.world.omits_temporary` is a single `Option<Concrete>` overwritten with `None` by any later `[0u8; 0]` and compared only against the outer return type `ty`—so `{ let x = 1; let a = [&x; 0]; let _ = [0u8; 0]; a }` and `(0u8, [&x; 0])` both bypass `Fault::UseAfterFree`.
  - Replace the single overwritable `Option<Concrete>` with a sticky taint (either rejecting `points_to_temporary(value)` directly inside `repeat` during const evaluation or recording tainted zero-length values and checking them recursively during `freeze`).
- **3. Eliminate double-testing on long `|` patterns with bindings ([`rattle/compiler/elaborate/src/walk/matches.rt:66-76`](/rattle/compiler/elaborate/src/walk/matches.rt#L66-L76), [`rattle/compiler/elaborate/src/walk/patterns.rt:125-127,232-238,567-631`](/rattle/compiler/elaborate/src/walk/patterns.rt#L567-L631)):**
  - When `plan_alternatives` exceeds its decision-tree limit, `match_pattern` runs `first_of(..., binds = false)` and then `bind_tested` runs `first_of(..., binds = true)`, calling `test_only` on every alternative twice (trapping or misbinding if a constant's `PartialEq` changes answer).
  - Record the matched alternative index in a temporary discriminant during `test` and switch on it during `bind` instead of re-evaluating alternative tests.
- **4. Close untracked borrowck, dropck, `const fn`, and closure holes ([`rattle/compiler/borrowck/src/witnesses/values.rt:38-146`](/rattle/compiler/borrowck/src/witnesses/values.rt#L38-L146), [`rattle/compiler/proving/statements/src/functions/dangling.rt:13-39`](/rattle/compiler/proving/statements/src/functions/dangling.rt#L13-L39), [`rattle/compiler/proving/prover/src/constants.rt:121-177,297-315`](/rattle/compiler/proving/prover/src/constants.rt#L121-L177), [`rattle/compiler/typeck/src/checker/closures/expectations.rt:96-114`](/rattle/compiler/typeck/src/checker/closures/expectations.rt#L96-L114), [`rattle/compiler/elaborate/src/closures/captures.rt:230-300`](/rattle/compiler/elaborate/src/closures/captures.rt#L230-L300)):**
  - Preserve all lifetimes flowing through intermediate impls (`Source::General` / `Source::Impl`) in `borrowck/src/witnesses/values.rt` (`read_value`/`unread_value`/`renamed`) and `families/projections.rt` so signatures cannot lose associated-type lifetimes in unproved builds.
  - Enforce mechanically in `borrowck` (not only in the untrusted proof generator) that `Drop` bodies cannot pass `#[may_dangle]` parameters into `fn` pointers or `dyn` values.
  - Track compile-time `const`-eval callees and refuse `const`s calling functions in `unproved` modules in `prover/src/{select,verdict}.rt` (recording any remaining `const fn` `requires` gap clearly if full compile-time `requires` verification needs a follow-up).
  - Fix `Copy` closure `FnOnce` via `for<'a>` supertrait (`expectations.rt:96-114`, `solver.rt:158-167`) and `move` closure capture omissions under `_ | None` / full ranges `0..=255` and coerced `&mut` arms (`captures.rt:230-300`).
- **Verification:**
  - Add negative and behavioral regression tests for each closed hole: `static S: MaybeUninit<AtomicU32> = MaybeUninit::uninit()` read from `const` (while confirming `const NONE: Option<Cell<u8>> = None` still keeps its value), `{ let x = 1; let a = [&x; 0]; let _ = [0u8; 0]; a }` and `(0u8, [&x; 0])`, long `|` pattern with stateful `PartialEq`, intermediate-impl associated-type lifetime laundering, `#[may_dangle]` passed to `fn`/`dyn`, `const` calling an `unproved` function, and `Copy`/`move` closure capture tests.
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) for each closed hole.
  - Run `quest test --tier pr` (and `quest test --tier gate` proving `//library/core..std`, `//compiler:proved`, and `//compiler:verdicts`) with zero new axioms.

## Related

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - sibling `m2` frontend/borrowck soundness quest (PR `#110`)
- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` compiler soundness quest (PR `#46`)
- [Fail closed on ProvedMir axioms, nested FFI bool, and --weak-contracts errors](/quest/m2/close-verified-mir-axioms-ffi-bool-and-weak-contracts.md) - companion `m2` compiler/FFI audit quest

## Hosts

- linux
- x86_64 - proves `interpreter`/`driver`/`elaborate`/`borrowck`/`proving`/`typeck`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
