# [M] Selectively land and re-prove origin/perf encoding, layout, and interpreter speedups

## Goal

Cherry-pick, fully re-prove (`//compiler:proved` and `//compiler:verdicts`), and verify the 6 encoding, ABI enum-layout, and MIR interpreter static-initialization commits from `origin/perf` (`eef352bbd`, `41630c33c`, `80851f182`, `0e07174e1`, `9dfcda83c`, `a1e950505`) with zero new axioms or unproved modules.

Non-goals: touching `rattle/compiler/backend/codegen/optimizing/` O3 passes (parked in [`/quest/m2/reprove-perf-o3-codegen.md`](/quest/m2/reprove-perf-o3-codegen.md)) or deleting `origin/perf`.

## Plan

- **Scope (6 commits from `origin/perf`):**
  - `eef352bbd` + `41630c33c`: `rattle/compiler/encoding` (`spliced.rt`, `numbers.rt`, `proofs/Answers/Numbers.antt`) and `rattle/compiler/backend/bodies/src/layouts/writing.rt` — avoid repeat-history allocation for plain interface writes and check wide stored offsets in pairs.
  - `80851f182`: `rattle/compiler/backend/abi/layout` (`composite.rt`, `gaps.rt`, `arrange.rt`, `tests/src/tests.rt`) — scan large ordered explicit enum tags in one pass.
  - `0e07174e1`, `9dfcda83c`, `a1e950505`: `rattle/compiler/interpreter` and `abi/layout` (`held.rt`, `types.rt`, `memory.rt`, `statics.rt`, `world.rt`, tests) — initialize packed lazy/eager `u8` statics directly with fallback-permission coverage.
- **Verification & gating:**
  - Audit each commit and author any missing `.antt` proofs for `encoding`, `bodies`, `abi/layout`, and `interpreter` (only `41630c33c` currently includes a proof edit).
  - Run `bazel test //compiler:proved //compiler:verdicts` plus `//compiler/backend/abi/layout/...`, `//compiler/encoding/...`, and `//compiler/interpreter/...` tests.
  - Verify interface/MIR payload byte-for-byte parity on `library/core..std` against `main` **after stripping each file's header** (since `rattle/compiler/cli/src/header.rt` embeds the compiler's own source hash in every header) so encoding optimizations cannot alter emitted MIR or interfaces.
  - Drop any individual commit whose proof obligation is disproportionate to its measured speedup, noting the decision in the PR.

## Related

- [Selectively land and re-prove `origin/perf` prover, driver, CLI, and bootstrap speedups](/quest/m1/prover-and-cli-perf.md) - sibling `origin/perf` triage quest
- [Re-prove or drop parked `origin/perf` O3 codegen commits and delete branch](/quest/m2/reprove-perf-o3-codegen.md) - handles parked O3 commits and removes `origin/perf`

## Hosts

- linux
- x86_64 - re-proving compiler crates and running Bazel interpreter/layout suites require x86-64 Linux
