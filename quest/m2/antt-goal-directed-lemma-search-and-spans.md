# [M] Expose elaborated goal-directed lemma search and enclosing theorem spans in AnTT

## Goal

Expose two native, machine-readable agent-DX capabilities directly in AnTT (replacing 530 LOC of fragile host-side syntax scraping being removed from `kixel-ai/snek` per [`#231`](https://github.com/kixel-ai/rattle/issues/231)): (1) goal-directed lemma search (`antt search --json` or equivalent subcommand) using AnTT's real parser, operator precedences (including user-defined infix operators from project mounts/crates), and elaborated/unifiable terms to rank matching lemmas across stdlib and crate dependencies, and (2) structured enclosing declaration names/spans on AnTT refusal and error diagnostics (`--json` and human stderr) so callers never need to scrape `.antt` lines backwards to find which theorem or lemma failed.

Non-goals: weakening AnTT kernel admission or tactic soundness, adding a duplicate Rust-side parser in `kixel-ai/snek`, or changing Rattle's compiler/logic proofs.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ plan `[M]` `m2` quest closing [`#231`](https://github.com/kixel-ai/rattle/issues/231) directly inside `antt/crates/{antt-elab,antt-cli}` so LLM proving agents and `snek lookup` query AnTT's real elaborated terms and structured diagnostics instead of maintaining host-side precedence tables and text scrapers (rejected: keeping fragile text-scraping heuristics in `kixel-ai/snek`).

- **1. Elaborated goal-directed lemma search (`antt/crates/antt-elab/src/ide.rs`, `antt/crates/antt-cli/src/lib.rs`):**
  - Add a structured query subcommand (e.g., `antt search --goal <expr>` / `--conclusion <expr>` with `--json`, `--limit N`, and optional `--module` / `--project` scope, accepting both raw surface expressions parsed under the active project's real fixity table and elaborated goal context from a file+position).
  - Match candidate exported theorems/lemmas/abbrevs across the project and mounted libraries by head/conclusion unification (accounting for implicit/explicit binders, compound arguments such as `R (a + b) c` vs `R x y`, and user-defined infix operators), ranking more specific matches ahead of generic heads (`≡`, `≤`) instead of alphabetical ties.
  - Emit deterministic JSON records containing fully qualified module + item name, file path + span, printed signature, match kind/specificity score, and required implicit/premise summary.
- **2. Enclosing declaration name & span in AnTT diagnostics (`antt/crates/antt-elab/src/report.rs`, `antt/crates/antt-elab/src/message.rs`, `antt/crates/antt-cli/src/lib.rs`):**
  - Thread the active enclosing top-level/nested declaration name (theorem, lemma, abbrev, data, record, or module item) and its declaration span into every elaboration/type/tactic refusal diagnostic emitted by `report.rs` / `antt-cli`.
  - Expose the enclosing declaration (`declaration: Option<{ name, module, span }>`) in AnTT's structured JSON error output (and concisely in text diagnostics where helpful without breaking existing golden test fixtures or updating golden fixtures explicitly).
- **3. Tests & verification:**
  - Add unit and CLI integration tests in `antt/crates/antt/` and `antt/crates/antt-elab/` covering: compound goal arguments (`R (a + b) c`), user-defined infix operators from mounted libraries, specificity ranking for `≡`/`≤`, multi-module project search, JSON schema stability, and enclosing declaration reporting across nested/mutual theorem failures and tactic refusals.
  - Run `antt/devloop.sh --landing`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier pr` / `gate`.

## Closes

- [#231](https://github.com/kixel-ai/rattle/issues/231)

## Related

- [Expose session::print_texts and generated antt-project.json in rattle and dev.bzl](/quest/m2/expose-print-texts-and-antt-project.md) - open PR `#126` exposes generated `antt-project.json` for Rattle crates so `antt search` / `antt info` work directly on Rattle proof projects
- [Split monolithic antt-elab crate to cut incremental AnTT rebuild time](/quest/m2/split-monolithic-antt-elab-crate.md) - sibling `m2` `antt-elab` refactoring quest

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, `check-static.sh`, and `quest test --tier pr`
- macos - verifies `rattle/bootstrap/check-static.sh`
