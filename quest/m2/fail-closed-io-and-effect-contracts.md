# [M] Make IO contracts, syscall families, Allows.antt, and spec marks fail closed

## Goal

Eliminate silent effect- and IO-specification blind spots across Rattle's logic and contract frontend: require explicit `always io` on every IO-clause function, replace stringly-typed syscall predicates (`is_named`) and incomplete `bytes_in`/`bytes_out`/`all_but` checks with a closed `SysCall` enum and semantic `CallFamily` groupings, remove phantom `a_start` sessions from `own_calls`, make `specs/Allows.antt` fail closed on exempt targets and ambiguous paths, and stop `spec { ... requires run ensures }` and closure `spec` from silently erasing crate `#![total]`/`#![never_panics]` marks.

Non-goals: rewriting all 160 existing `specs/Allows.antt` files into new in-source `#[allows(...)]` attribute syntax in one shot (deferred as a potential future ergonomics pass once `Allows.antt` is mechanically fail-closed), or adding new Linux syscalls (`io_uring`, `seccomp`, `SCM_RIGHTS` are tracked in dedicated `m2` quests).

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ close all five effect/IO fail-open gaps in one cohesive logic + statements pass while hardening `Allows.antt` in place rather than migrating 160 `Allows.antt` files to new attribute syntax (rejected: replacing all 160 `Allows.antt` files in a single `[XL]` syntax rewrite; leaving `is_named` stringly-typed or `always io` optional outside `main`; keeping `spec` silently overriding `#![total]`/`#![never_panics]`).

- **Require `always io` on every IO-clause function ([`rattle/compiler/proving/statements/src/clauses.rt`](/rattle/compiler/proving/statements/src/clauses.rt#L103-L108), [`entry.rt`](/rattle/compiler/proving/statements/src/entry.rt#L58-L62)):**
  - Today only `main` returns `Error::IoWithoutAlways`; every other function with `requires io` or `ensures io` silently defaults missing `always io` to `⊤`, allowing arbitrary syscalls.
  - Enforce `Error::IoWithoutAlways` in `functions.rt::state_function` and `descriptions/src/clauses.rt` for every function with `requires io` or `ensures io` (requiring an explicit `always io { ⊤ }` whenever unrestricted IO is genuinely intended) and update existing stdlib/test IO signatures.
- **Typed `SysCall` / `CallFamily` predicates & non-phantom `own_calls` ([`rattle/logic/guarantees/src/Calls.antt`](/rattle/logic/guarantees/src/Calls.antt#L28-L29), [`rattle/logic/generated/src/Prelude/Allowed.antt`](/rattle/logic/generated/src/Prelude/Allowed.antt#L39-L71), [`rattle/library/std/specs/System/Io.antt`](/rattle/library/std/specs/System/Io.antt#L34-L88), [`Files.antt`](/rattle/library/std/specs/System/Files.antt#L43-L50), [`rattle/logic/descriptions/src/Io/Sessions.antt`](/rattle/logic/descriptions/src/Io/Sessions.antt#L21-L55)):**
  - Replace unvalidated `is_named : String → String → Bool` in IO/file specs with a closed `SysCall` inductive type generated from the Linux syscall table so misspelled syscall names (e.g., `"pwrite"` instead of `"pwrite64"`) fail type-checking instead of silently returning `false`.
  - Add semantic `CallFamily` groupings (`WriteFamily`, `ReadFamily`, `OpenFamily`, `AcceptFamily`, `NetSendFamily`, `NetRecvFamily`) so `all_but` cannot ban `"write"` while silently permitting `writev`/`pwrite64`/`pwritev2`/`sendto`/`sendmsg`/`sendfile` (or ban `"recvfrom"`/`"accept4"` while permitting their `_no_address` rows), and make `bytes_in`/`bytes_out` family-complete (covering positional, vectored, socket, and zero-copy transfer calls, or requiring `Transfers`-style total-call exhaustion).
  - Fix `Io/Sessions.antt:49-53` so `own_calls` no longer admits phantom `a_start` (`name = ""`) entries that `all_calls` erases (making fabricated sessions impossible in `own_calls` proofs).
- **Fail-closed `specs/Allows.antt` ([`rattle/compiler/proving/statements/src/functions/allowances.rt`](/rattle/compiler/proving/statements/src/functions/allowances.rt#L257-L403)):**
  - Call `can_have_one` inside `find_misleading` (`allowances.rt:257-285`) so any `Allows.antt` entry targeting only exempt items (`main`, `async`, foreign, IO-clause, whole-`spec`, or `dyn` methods) fails loudly instead of passing as a silent no-op.
  - Reject ambiguous path entries that match both a function and a module/type/trait sharing the same path (`has_function_at` at line 276) instead of silently applying to the wrong item or suppressing type-path errors. (Syscall name validity in `calls_named` is already enforced in AnTT by `AreKnownCalls` at [`rattle/logic/generated/src/Prelude/Allowed.antt:43`](/rattle/logic/generated/src/Prelude/Allowed.antt#L43), so keep that single source of truth rather than duplicating the table in `allowances.rt`.)
- **Stop `spec` and closure `spec` from silently stripping crate `#![total]` / `#![never_panics]` ([`rattle/compiler/proving/statements/src/functions/beside.rt`](/rattle/compiler/proving/statements/src/functions/beside.rt#L104-L184), [`rattle/compiler/proving/descriptions/src/clauses/beside.rt`](/rattle/compiler/proving/descriptions/src/clauses/beside.rt#L78-L151), [`descriptions/src/claims.rt`](/rattle/compiler/proving/descriptions/src/claims.rt#L607-L619), [`statements/src/stating.rt`](/rattle/compiler/proving/statements/src/stating.rt#L401-L411)):**
  - Relax `may_stand_beside` (`descriptions/src/clauses/beside.rt:78-100`) and `Error::MarkBesideSpec` (`statements/src/functions/beside.rt:176-184`)—which currently forbid `#[partial]` beside `spec { λ run. ... requires run ensures }`—so that `#[partial]` is **allowed and required** whenever such a `spec` (on an ordinary function or `main`) weakens the crate's `#![total]` default (and require an explicit opt-out when weakening `#![never_panics]` on non-`main` functions, while keeping `main` unable to cancel `#![never_panics]` and continuing to reject contradictory combinations like `#[total]` beside a `partial` spec).
  - For closures in `#![total]` or `#![never_panics]` crates (which use plain `spec { λ run. partial ... }`, not `requires run ensures`), require an explicit `#[partial]` attribute on the closure (or an explicit `total` triple) whenever a closure `spec` weakens the enclosing crate's mark instead of silently dropping `#![total]` at `statements/src/stating.rt:401-411`.
  - Run `with_reading_checked` in AnTT on generic trait method impls (`descriptions/src/clauses/beside.rt::marks_of`), closing the unchecked syntactic-parse divergence with `main`.
- **Verification & bootstrap:**
  - Add negative tests covering: non-`main` `ensures io` without `always io`, unknown syscall name in IO spec, `bytes_out` seeing `pwrite64`/`writev`, `Allows.antt` entry on `main`/`async` rejected, and `spec { ... requires run ensures }` / closure `spec` weakening `#![total]` without `#[partial]` rejected (plus positive tests confirming `#[partial]` beside a weakening `spec` is accepted).
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) and [`rattle/compiler/proving/statements/README.md`](/rattle/compiler/proving/statements/README.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md) - adds `io_uring` entries to the Linux syscall table
- [Expose typed Linux seccomp filter builder and AF_UNIX SCM_RIGHTS fd passing](/quest/m2/linux-seccomp-and-scm-rights.md) - complementary typed Linux syscall filtering
- [Add narrow modeled external-child std::process::Command](https://github.com/kixel-ai/rattle/pull/36) - adds child-process entries to `calls_with_children`

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `rattle/logic`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
