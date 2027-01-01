# [M] Expose elaborated goal-directed lemma search in AnTT and preserve declaration names in rattle diagnostics

## Goal

Close [`#231`](https://github.com/kixel-ai/rattle/issues/231) so `kixel-ai/snek` and LLM proving agents never maintain host-side AnTT syntax/line scrapers: (1) expose elaborated goal-directed lemma search directly in AnTT (`antt search --json` or equivalent subcommand) using AnTT's real parser, operator precedences (including user-defined infix operators from project mounts/crates), and elaborated/unifiable terms to rank matching lemmas across stdlib and crate dependencies; and (2) stop dropping the enclosing declaration name (which `antt report` at [`antt/crates/antt-cli/src/lib.rs:3662-3743,4176-4249`](/antt/crates/antt-cli/src/lib.rs#L3662-L3743), `antt check`'s `print_in_lines` at [`lib.rs:3201`](/antt/crates/antt-cli/src/lib.rs#L3201), and [`antt-facade::Error::declaration()`](/rattle/compiler/antt-facade/src/report.rs#L115) already capture) inside `rattle`'s error translation ([`rattle/compiler/antt/src/send.rt:488-498`](/rattle/compiler/antt/src/send.rt#L488-L498)) and diagnostic renderer ([`rattle/compiler/cli/rattle/src/sources.rt:237`](/rattle/compiler/cli/rattle/src/sources.rt#L237)), plus fix any remaining `antt` error path that drops the declaration name.

Non-goals: duplicating `antt report`'s existing `declaration_reports` JSON schema inside `antt-elab/src/report.rs`, weakening AnTT kernel admission or tactic soundness, or maintaining a duplicate Rust-side AnTT parser in `kixel-ai/snek`.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; refined Part 2 after round-1 review verified `antt report` and `antt check` already report declaration names while `rattle`'s `send.rt` and `sources.rt` drop `facade::declaration`): ✅ plan `[M]` `m2` quest closing [`#231`](https://github.com/kixel-ai/rattle/issues/231) by adding native goal-directed lemma search in `antt` and plumbing `facade::declaration()` cleanly through `rattle`'s diagnostics without duplicating `antt report`'s existing JSON schema (rejected: keeping fragile text-scraping heuristics in `kixel-ai/snek`; duplicating `declaration_reports` inside `report.rs`).

- **1. Elaborated goal-directed lemma search (`antt/crates/antt-elab/src/ide.rs`, `antt/crates/antt-cli/src/lib.rs`):**
  - Add a structured query subcommand (e.g., `antt search --goal <expr>` / `--conclusion <expr>` with `--json`, `--limit N`, and optional `--module` / `--project` scope, accepting both raw surface expressions parsed under the active project's real fixity table and elaborated goal context from a file+position).
  - Match candidate exported theorems/lemmas/abbrevs across the project and mounted libraries by head/conclusion unification (accounting for implicit/explicit binders, compound arguments such as `R (a + b) c` vs `R x y`, and user-defined infix operators), ranking more specific matches ahead of generic heads (`≡`, `≤`) instead of alphabetical ties.
  - Emit deterministic JSON records containing fully qualified module + item name, file path + span, printed signature, match kind/specificity score, and required implicit/premise summary.
- **2. Preserve enclosing declaration names in `rattle` diagnostics & audit `antt` error paths (`rattle/compiler/antt/src/send.rt:488-498`, `rattle/compiler/cli/rattle/src/sources.rt:237`):**
  - Audit `antt check` / `antt report` error paths for any case where a refusal or parse/scope error drops the enclosing declaration name (documenting `antt report`'s existing `declaration_reports` schema for standalone `antt` callers).
  - In [`rattle/compiler/antt/src/send.rt:488-498`](/rattle/compiler/antt/src/send.rt#L488-L498): preserve `facade::declaration(raw)` on both `Error::Undefined` and rangeless `Error::Rejected` (instead of discarding it or writing `String::new()`).
  - In [`rattle/compiler/cli/rattle/src/sources.rt:237`](/rattle/compiler/cli/rattle/src/sources.rt#L237) (and `rattle`'s `--diagnostic-format json` emitter): expose the non-empty enclosing `declaration` name on AnTT proof/contract diagnostics so `snek` and proving agents receive the failing theorem/lemma directly without scraping `.antt` lines backwards.
- **3. Tests & verification:**
  - Add unit and CLI integration tests in `antt/crates/antt/`, `antt/crates/antt-elab/`, and `rattle/tests/config/` covering: compound goal arguments (`R (a + b) c`), user-defined infix operators from mounted libraries, specificity ranking for `≡`/`≤`, multi-module project search, JSON schema stability, and `rattle` stderr/JSON diagnostics carrying the enclosing theorem/lemma name on rejected and undefined AnTT proof errors.
  - Run `antt/devloop.sh --landing`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier pr` / `gate` (including seeded 5-stage bootstrap since `rattle/compiler/cli/**` changes).

## Closes

- [#231](https://github.com/kixel-ai/rattle/issues/231)

## Related

- [Expose session::print_texts and generated antt-project.json in rattle and dev.bzl](/quest/m2/expose-print-texts-and-antt-project.md) - open PR `#126` exposes generated `antt-project.json` for Rattle crates so `antt search` / `antt info` / `antt report` work directly on Rattle proof projects
- [Split monolithic antt-elab crate to cut incremental AnTT rebuild time](/quest/m2/split-monolithic-antt-elab-crate.md) - sibling `m2` `antt-elab` refactoring quest

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, `check-static.sh`, seeded 5-stage bootstrap, and `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh`
