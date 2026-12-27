# AnTT soundness hardening and verified O3 codegen

## Goal

Harden AnTT's weakest trust boundaries by closing the open `F` (false-statement) cache and elaborator soundness bugs recorded in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md), and finish triaging `origin/perf` by re-proving (or explicitly dropping) its 3 parked O3 codegen commits.

Non-goals: rewriting AnTT's proved kernel Lean proof (unpublished upstream) or adding new axioms to Rattle's logic/stdlib.

## Required

- [Add path-scoped AnTT, bootstrap, and Rattle proof gates to `quest.toml`](/quest/m0/quest-toml-gates.md)
- [Close PR #6 compiler proof debt and verify clean bootstrap](/quest/m0/verify-pr6-compiler-and-bootstrap.md)
- [Profile AnTT proving bottlenecks and land top cache/elaborator speedups](/quest/m1/antt-proving-hotspots.md)
