# [S] Report every --weak-contracts outcome in JSON

## Goal

`rattle theorem --weak-contracts --diagnostic-format json` gives one record for each contract it considered: `ProvedWeak`, `NotProvedWeak`, `Unknown` or `Skipped`, the last two with a structured reason. A consumer never has to read silence as strength.

Non-goals: new strength checks, uniqueness (`--tight`), or changing the verdict or the human-readable warnings.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` `#207`): ✅ keep this apart from the fail-closed fixes that PR `#205` plans for the same file (rejected: adding a schema change to that urgent soundness quest).

- [`find_weak`](/rattle/compiler/proving/prover/src/theorem/weak.rt) keeps only questions whose check succeeded, and drops every error. Return each question's outcome instead.
- Separate "antt finished and could not prove it weak" (`NotProvedWeak`) from a limit or timeout (`Unknown`). If the facade can't tell these apart, report `Unknown`. `NotProvedWeak` must not be described as strong.
- The questions come from [`statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt), which passes over `main`, closures, `async fn`, traits and impls, opaque results, starred clauses and `io` clauses. Report each as `Skipped` with its reason, decided where it is passed over and not in a second list.
- End with a record that counts each outcome, so a cut-off stream is detectable.
- Document the records beside the other JSON output, and extend `rattle/tests/prover/contract_strength.sh` with one case for each outcome and skip reason, including a forced step limit.
- `rattle/compiler/cli/**` changes, so run the seeded 5-stage `./bootstrap.sh <seed>`, then the gate tier.

## Waiting

- kixel-ai/rattle: the `--weak-contracts` fixes planned in https://github.com/kixel-ai/rattle/pull/205 land first, since they rewrite the same function. Check that the PR is merged and that `quest/m2/close-verified-mir-axioms-ffi-bool-and-weak-contracts.md` is gone from `main` again.

## Related

- [Complete contract-list closure](/quest/m2/contract-list-v2-closure.md) - sibling from the same issue
- [kixel-ai/rattle#207](https://github.com/kixel-ai/rattle/issues/207) - closed by the refinement quest
- [kixel-ai/snek#838](https://github.com/kixel-ai/snek/issues/838) - consumer, `snek audit`

## Hosts

- linux
- x86_64 - seeded 5-stage bootstrap and compiler proofs
