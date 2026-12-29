# [M] Reduce prover memory footprint and fix GAT/trait-bound proof generation

## Goal

Substantially cut prover peak RSS and generated proof/contract size on large generic crates—and unblock generic associated type (GAT) and trait-bound proofs—by porting the proved compiler scaling improvements from [`cykaan/rattle-tr`](https://github.com/cykaan/rattle-tr), plus unused private-constant pruning and incremental MIR diffing, with full compiler re-proving and measured peak-RSS/wall-time benchmarks.

Non-goals: raising `--max-proof-steps` (added in [PR #20](https://github.com/kixel-ai/rattle/pull/20)), adding Rust-dialect (`.rs`) compatibility shims, or weakening any generated proof obligation.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ adopt community prover scaling and GAT proof fixes in `m2` to directly accelerate large `kixel-ai/rattle2` crates (`kuic_connection`, `kodecs_*`, `moq_*`).

- **Prover term memory & contract/description deduplication ([`rattle/compiler/antt/src/`](/rattle/compiler/antt/src/), [`rattle/compiler/proving/descriptions/src/`](/rattle/compiler/proving/descriptions/src/), [`rattle/compiler/proving/statements/src/`](/rattle/compiler/proving/statements/src/)):**
  - Port `cykaan/rattle-tr`'s boxed/shared term-path representation (~50% lower term memory: commits `8e1158252`, `ca1192a56`, `1dd4d95f8`).
  - Port deduplication of repeated large closed subterms in generated contracts and descriptions into shared `let` bindings (`110759c57`, `e94a1541e`), round-based contract stating with linear choice variables (`34e86cff4`), and packing checks as they are built (`c8045aa44`, `7ed13539e`, `9d627e563`).
  - Evaluate pruning unused private constants from generated proofs (`shogochiai/rattle`) and comparing checked MIR without reloading unchanged source files on incremental edits (`openrattleorg#721`).
- **GAT & trait-bound proof-generation fixes (`rattle/compiler/proving/`):**
  - Port `cykaan/rattle-tr`'s proved fixes for generic associated types and trait bounds: fields typed by a GAT taking type parameters (`ddf365bc3`), propagating generic-method bounds across crates (`ce8e6bdaa`), holding a GAT's bound as long as its trait's / resolving it to its impl at known size (`c26560770`, `0d85fdceb`), sharing closure contract definitions in the theorem step (`033323896`), and preventing private-field unused-impl leakage (`f1aaf57b2`) and lifetime-less bound drops (`b299cb7b2`).
  - Also address upstream [`anthropics/rattle#1795`](https://github.com/anthropics/rattle/issues/1795) (using another crate's struct by value when `Copy` depends on a private field's associated type) if not already resolved by the above.
- **Provenance & verification:**
  - Verify Apache-2.0 licensing and record full provenance (repo, commit SHA, author, local adaptations) for every ported commit.
  - Benchmark peak RSS and proving wall time before/after on `rattle/library/std`, `//compiler:proved`, and a synthetic generic/deep-type stress crate; confirm measurable peak-RSS reduction and zero regression on small crates.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Selectively land and re-prove `origin/perf` prover, driver, CLI, and bootstrap speedups](/quest/m1/prover-and-cli-perf.md) - sibling `m1` prover speedups (`PR #21`)
- [Add incremental per-function verdict caching for edited crates](/quest/m2/incremental-per-fn-verdicts.md) - builds on `openrattleorg#721`'s unchanged-source skip with per-function cached certificates

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle`, benchmarks prover RSS, and runs `//compiler:proved` and `//compiler:verdicts`

## Implementation record

- The existing theorem selector already removes private constants, read-only statics, and unused impls
  outside the reached item set. This was checked in `rattle/compiler/proving/prover/src/select.rt`,
  including `reached_from` and `is_private_constant`. No separate pruning subsystem was added.
- The existing incremental driver already compares touched checked-MIR batches before reusing results.
  `rattle/compiler/driver/src/back/lasting.rt` computes changed batches in `renew_given` and
  `rattle/compiler/driver/src/bodies/kept.rt` reuses only untouched batches. The planned
  `openrattleorg/rattle#721` behavior is therefore present and was evaluated as already covered.
- Seeded x86_64-linux bootstrap completed with byte-identical stages 4 and 5. The final compiler hash was
  `3a1540fea23b1a6947b4111cfa6137007bd20c4eaa078e93bef913c07ce34ac0`.
- `bazel test //compiler:proved //compiler:verdicts` passed 307 tests before the final bootstrap refresh.
  `bazel build //library/std:std` passed after the refresh. The push-time compiler proof rerun reached the
  Bazel actions but the host's strict sandbox could not resolve its `/bin/cp` symlink, which points into
  `/run/current-system/sw`; this is recorded in the PR validation rather than treated as a proof result.
- Direct theorem measurements used a process-tree RSS sampler. For `library/std`, origin/main measured
  122.463 s and 8940.9 MiB peak aggregate RSS, while this branch measured 132.305 s and 8151.2 MiB.
  For synthetic generic/deep-type `bounds/deep`, origin/main measured 7.617 s and 757.7 MiB, while this
  branch measured 4.917 s and 665.3 MiB. The compiler representative baseline could not be built within
  the measurement window because external `antt_elab` compilation exceeded 370 s.
