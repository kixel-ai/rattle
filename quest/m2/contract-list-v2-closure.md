# [M] Make contract-list a complete public-contract closure (v2)

## Goal

`rattle contract-list` version 2 describes everything a crate's public contracts mean, so a tool can tell whether two revisions have the same public contract, and learns from `complete: false` and `unknown_reasons` when it can't. An edit that only touches `specs/*.antt` or `specs/Allows.antt` changes the list.

Non-goals: deciding whether one contract refines another ([compiler-owned refinement](/quest/m2/contract-refinement-check.md)), saying that a contract is proved, or judging its strength.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` `#207`): ✅ back v2 with the compiler's checked `Contracts` and AnTT interfaces (rejected: hashing source text, which misses imports and macros and reports formatting as change; a second AnTT evaluator in `snek`, which would drift from the compiler).

- **What v1 leaves out** ([`contract_list.rt`](/rattle/compiler/cli/rattle/src/contract_list.rt), [`docs/CONTRACTS-JSON.md`](/rattle/docs/CONTRACTS-JSON.md)): it reads no `specs/`; sets `clauses_complete: false` for contracts inherited from another crate's trait; gives clauses, models and ghost fields as source text; gives `null` for another crate's models; cuts types off at `MAX_WRITTEN` and drops lifetimes ([`names.rt`](/rattle/compiler/cli/rattle/src/contract_list/names.rt)); omits derived and unchanged default methods; and writes `x86_64-linux` as a constant.
- **Per exported item:** effective marks (the crate's and its own), resolved inherited clauses, and a canonical digest of its elaborated contract that covers every definition it reaches in `specs/`, `Model`, `Owns` and ghost fields, including other crates'. The digest must not depend on paths, formatting, item order or job count.
- **Per crate:** digests of `specs/Allows.antt` and of each dependency's contracts; the axioms, foreign functions and `unproved` modules it rests on; and the real target, features, `cfg`, and compiler, logic and standard-library stamps.
- **Fail closed:** no silent truncation. Any gap sets `complete: false` with a structured reason at the item and at the crate.
- **Version:** bump `version` to `2` and replace v1 rather than keeping both. Since v2 needs checked contracts, decide at argument parsing what inputs the step requires, and refuse when they are missing.
- **Tests:** extend `rattle/tests/unproved/contract_list` with pairs that differ only in a spec, an `Allows.antt` row, a dependency's model, an inherited external-trait clause or a macro's output (the digest changes), pairs that differ only in formatting or order (it doesn't), and a type longer than v1's limit.
- **Verification:** `rattle/compiler/cli/**` changes, so run the seeded 5-stage `./bootstrap.sh <seed>` that [`AGENTS.md`](/AGENTS.md) asks for, then the gate tier, with no new axioms.

## Related

- [Compiler-owned contract refinement](/quest/m2/contract-refinement-check.md) - compares two of these closures
- [Structured --weak-contracts outcomes](/quest/m2/weak-contract-outcome-records.md) - sibling from the same issue
- [Make rattle CLI flags fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - changes the same CLI's option checks and stamps
- [kixel-ai/rattle#207](https://github.com/kixel-ai/rattle/issues/207) - closed by the refinement quest
- [kixel-ai/snek#839](https://github.com/kixel-ai/snek/issues/839) - consumer, `snek-semver`

## Hosts

- linux
- x86_64 - seeded 5-stage bootstrap and compiler proofs
