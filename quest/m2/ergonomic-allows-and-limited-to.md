# [M] Stabilize specs/Allows.antt parsing and lift limited_to placement and composition restrictions

## Goal

Promote Rattle's crate-wide `specs/Allows.antt` and per-function `limited_to` effect policies from "provisional" hacks to ergonomic, composable primitives—without duplicating PR `#88`'s `fail-closed-io-and-effect-contracts.md` soundness hardening (`SysCall`/`CallFamily`, `always io`, exempt-item refusal)—by replacing brittle raw-text parsing in `read_allowances` and `is_just_a_limit`, lifting `limited_to` placement restrictions (`#[total]`, `#[never_panics]`, trait methods, impls of generic trait methods, closures), and decoupling `calls_named` from unconditionally permitting heap aborts/`allocations`.

Non-goals: duplicating PR `#88`'s replacement of stringly `is_named`/`all_but` with `SysCall`/`CallFamily` or its `Allows.antt` exempt-item/ambiguous-path checks, rewriting all 160 existing `Allows.antt` files into new Rust-attribute syntax, or lifting `async fn` `io`/`spec` restrictions (tracked separately as a follow-up issue).

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ plan post-PR-#88 `specs/Allows.antt` & `limited_to` ergonomics as a parallel `m2` quest (`## Related` to PR `#88`) so OOM-free / syscall-restricted crates (`moq`, `kodecs`, `klaw`, `snek`) can express exact effect budgets cleanly without fighting textual parser landmines or forced `allocations` bundling (rejected: leaving `Allows.antt`/`limited_to` provisional; rewriting 160 `Allows.antt` files into in-source attributes).

- **Replace brittle textual parsing in `read_allowances` and `is_just_a_limit`:**
  - Replace the quote-splitting scanner in `read_allowances` ([`rattle/compiler/proving/statements/src/functions/allowances.rt`](/rattle/compiler/proving/statements/src/functions/allowances.rt#L216-L242), which breaks on `{-` block comments anywhere in the file, strings outside the list, helper `abbrev`s, or imported constants) with structured token/AnTT-elaborated allowance inspection (coordinating with PR `#88`'s `SysCall`/`CallFamily` representation).
  - Replace the stripped-string matcher in `is_just_a_limit` ([`rattle/compiler/proving/statements/src/functions/conflicts.rt`](/rattle/compiler/proving/statements/src/functions/conflicts.rt#L76-L84), which requires the exact literal token spelling `λ run. limited_to (..) this-clauses run`) with proper AST/elaborated recognition, and export `limited_to` cleanly instead of relying solely on positional lambda binding in [`rattle/compiler/proving/statements/src/functions/guarantees.rt`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L256).
- **Lift `limited_to` placement restrictions (`conflicts.rt`, `functions.rt`, `closures/`):**
  - Allow `limited_to` alongside item-level `#[total]` and `#[never_panics]` (today crate `#![total]` works with `limited_to`, but item `#[total]` is refused at `conflicts.rt:20-69`!).
  - Allow `limited_to` on trait methods, impls of generic trait methods, and closures (composing cleanly with `F-Fn.{call-allows}` and preserving PR `#88`'s rule that weakening crate `#![total]`/`#![never_panics]` still requires explicit `#[partial]` / non-weakening check).
  - Document any remaining intentional exclusions (`async fn`, `spec rows`) with clear, actionable compiler diagnostics.
- **Decouple `calls_named` from unconditionally bundling `allocations`:**
  - Today [`rattle/logic/descriptions/src/Mode.antt`](/rattle/logic/descriptions/src/Mode.antt#L144-L153) and [`rattle/logic/generated/src/Prelude/Allowed.antt`](/rattle/logic/generated/src/Prelude/Allowed.antt#L42-L44) make `calls_named [...]` unconditionally permit `allocations` (including `runs_out_of_heap` aborts), making it impossible to declare a crate-wide policy that allows specific syscalls while forbidding heap aborts!
  - Add composable allowance constructors (e.g. `fallible_calls_named` / `only_calls_named` or an explicit `Allowance` union `plus`/`also` preserving backwards compatibility for existing `calls_named` callers) so crates can combine `no_more` or `fallible_allocations` with an explicit syscall allowlist.
- **Tests, docs & bootstrap verification:**
  - Add proof and negative-compiler tests under `rattle/tests/programs/allowing/` covering: `Allows.antt` with `{- ... -}` comments and helper `abbrev`s, item-level `#[total]`/`#[never_panics]` + `limited_to`, trait-method and closure `limited_to`, and a crate allowing specific syscalls under `fallible_allocations` that refuses an infallible `Vec::push` heap abort.
  - Update [`rattle/compiler/proving/statements/README.md`](/rattle/compiler/proving/statements/README.md#L67-L120) and `rattle/docs/REFERENCE.md`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- https://github.com/kixel-ai/rattle/pull/88 - `fail-closed-io-and-effect-contracts.md` hardens `Allows.antt` exempt items/ambiguous paths and replaces stringly `is_named`/`all_but` with closed `SysCall`/`CallFamily` types (coordinate `Allowed.antt`/`allowances.rt` edits cleanly)
- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `Allows.antt` and `limited_to`

## Hosts

- linux
- x86_64 - modifies `stated_logic` (`Mode.antt`/`Allowed.antt`) and prover statements, rebuilds `rattle/build/rattle`, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
