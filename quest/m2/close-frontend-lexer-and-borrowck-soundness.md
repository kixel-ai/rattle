# [M] Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes

## Goal

Close the remaining mechanical frontend, borrowck, trait-checking, and comment-lexer soundness holes documented in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) outside PR `#46`: circular associated-type bounds forging `Copy`/`Send`, unsized `str`/`[T]` impls skipping supertrait and method bounds, generic `const` blocks mis-sizing closures/async blocks, borrowck `'static` laundering on closures/async/returned `impl Trait`, `--` comment desync after tab/CR/NBSP across Rattle and AnTT lexers, and fail-open `binds_elsewhere` in `antt-facade`.

Non-goals: duplicating PR `#46` (`KD-007`/`KD-008` contract patterns, named-impl lifetimes, `DerefMove`, `builtin #`, 13+ tuple `Default`, `dyn Iterator` `nth`), changing Rust-dialect (`.rs`) compatibility behavior, or rewriting the trait solver from scratch.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ bundle the remaining self-contained frontend/traits/borrowck/lexer soundness holes into one parallel `m2` quest alongside PR `#46`, aligning Rattle and AnTT `--` comment lexing and rejecting confusable whitespace fail-closed (rejected: leaving unproved-build memory-corruption holes open because proved builds reject them; tolerating `\t--` / NBSP comment desyncs via prose warnings).

- **Circular associated-type bounds ([`rattle/compiler/traits/src/check/circular.rt`](/rattle/compiler/traits/src/check/circular.rt#L180-L189)):**
  - Today `add_part` returns `None` whenever `part_bound(...).0 != Head::Parameter(0)`, ignoring bounds on associated types (`Head::Part(_)`), so an impl can prove `<Self as Tr>::Assoc: Copy` or `Send` via itself and trap on dispatch.
  - Extend `add_part` to trace bounds whose subject is `Head::Part(_)` and projected associated types of `Self`, failing closed on any cycle.
- **Unsized `str` / `[T]` impl bound verification ([`rattle/compiler/traits/src/check/unsized_impls.rt`](/rattle/compiler/traits/src/check/unsized_impls.rt#L19-L169)):**
  - Today `check_members` skips trait supertraits and method `where` bounds, and `fits` (`unsized_impls.rt:158`) blindly `continue`s on open/projected types, letting invalid `str`/`[T]` impls pass.
  - Verify supertraits, method parameter bounds, and returned `impl Trait` bounds in `unsized_impls.rt` (failing closed whenever an unsized impl fails to satisfy any trait bound).
- **Generic `const` blocks naming closures or `async` blocks ([`rattle/compiler/typeck/src/checker/constants/blocks.rt`](/rattle/compiler/typeck/src/checker/constants/blocks.rt#L96-L119), [`constants.rt`](/rattle/compiler/typeck/src/checker/constants.rt#L385-L397)):**
  - Today `settle_const_block` fabricates `[T; 0]` for non-`Copy`/closure `const` blocks (allowing aliased `Vec` buffers), and `find_generic_closure` misses generic parameters referenced only by unassigned local variable types in `async` blocks (allowing safe OOB reads).
  - Refuse generic `const` blocks whose type names a closure or `async` block instead of fabricating `[T; 0]`, and scan all local variable types in `find_generic_closure`.
- **Borrowck `'static` & implied-bound holes ([`rattle/compiler/borrowck/src/regions/shapes/roles.rt`](/rattle/compiler/borrowck/src/regions/shapes/roles.rt#L190-L233)):**
  - Today `may_be_held` exempts non-dropped closure params and uncaptured coroutine params/lifetimes even when their associated types borrow, and `may_skip` drops implied bounds when `is_replaced_outside` holds, letting `for<'a>` closures/impls launder borrows to `'static`.
  - Conservatively retain any lifetime/type parameter appearing in associated-type projections or bounds of closures, coroutines, and returned `impl Trait` in `may_be_held`, and tighten/remove the `is_replaced_outside` skip in `may_skip`.
- **Comment-lexer desync (`\t`/`\r`/NBSP `--`, macro `--`, ad-hoc `split_once("--")`) & fail-open `binds_elsewhere` ([`rattle/compiler/syntax/src/antt_text.rt`](/rattle/compiler/syntax/src/antt_text.rt#L256-L277), [`scan.rt`](/rattle/compiler/syntax/src/scan.rt#L535-L549), [`syntax/expand/src/antt_text.rt`](/rattle/compiler/syntax/expand/src/antt_text.rt#L111-L174), [`antt/crates/antt-elab/src/token.rs`](/antt/crates/antt-elab/src/token.rs#L1036-L1168), [`rattle/compiler/antt-facade/src/product.rs`](/rattle/compiler/antt-facade/src/product.rs#L84-L119)):**
  - Treat `\t` and `\r` as whitespace/gap bytes before `--` in both `syntax/src/antt_text.rt` and `antt-elab/src/token.rs` (`dashes_begin_a_comment`), forbid unescaped `--` inside identifiers (requiring `«...»` if ever needed), reject NBSP (`\u{a0}`) and other invisible/confusable Unicode whitespace in `scan.rt::is_forbidden`, and handle `--` comments inside macro-rule `Finder` (`expand/src/antt_text.rt`).
  - Replace all ad-hoc `split_once("--")` calls (`descriptions/src/clauses/misread.rt:249`, `statements/src/functions/allowances.rt:249`, `prover/src/theorem/misread.rt:178`, `statements/src/clauses.rt:429`) with the proved `syntax::antt_without_comments` scanner.
  - Make `antt-facade/src/product.rs::binds_elsewhere` return `Result<bool, Error>` (failing closed on parse errors instead of `unwrap_or_default()`) and recurse into tuple/record/implicit `LamBinder`s.
- **Verification & bootstrap:**
  - Add negative regression tests for each closed soundness bug (cyclic `Copy`/`Send` assoc bound, invalid `str`/`[T]` supertrait impl, generic closure/`async` `const` block, `'static`-laundering closure/RPIT, `\t-- }` and NBSP `-- }` in Rattle clauses and AnTT plugin blocks, and malformed `spec` lambda in `binds_elsewhere`).
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`) plus `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` frontend/AnTT soundness quest (PR `#46`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `traits`/`typeck`/`borrowck`/`syntax`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
