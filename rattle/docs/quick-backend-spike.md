# Quick backend retirement spike

This report records the completed inventory and the blocked portions of the spike. It does not claim that the deletion decision is complete.

## Static inventory

Measured on `azure-x64` (`x86_64-linux`) at the claimed branch head on 2026-12-28. The two directories contain 3,280 tracked files, 610,243 tracked lines, and 27.96 MiB of tracked source. The backend contains 2,341,681 tracked lines, so the directories are 26.06% of `rattle/compiler/backend/` by tracked lines.

Rule-only dependency closures, using `bazel query 'kind(rule, deps(...))'`, are 1,465 rules for `//compiler:proved` and 714 rules for `//compiler:verdicts`. Of those, 100 proved rules and 23 verdict rules are under `backend/codegen/quick` or `backend/passes/quick-specialize`. These counts include support, test, and file-group rules. They are inventory counts, not executed-action shares.

## Measurements

| Metric | Current quick tree | Baseline-route variant | Method/status |
| --- | ---: | ---: | --- |
| tracked source | 610,243 lines / 27.96 MiB | same | `git ls-files`, `git grep`, `stat` |
| proved rule closure | 100 / 1,465 rules | pending | `bazel query` |
| verdict rule closure | 23 / 714 rules | pending | `bazel query` |
| `//compiler:proved` wall/RSS | pending | pending | full gated test was blocked by host resource pressure |
| `//compiler:verdicts` wall/RSS | pending | pending | full gated test was blocked by host resource pressure |
| `bazel-bin` disk footprint | pending | pending | no completed build output |
| `//compiler/cli/rattle` verdict `memory.peak` | pending | pending | no completed verdict action |
| Stage 3 → Stage 4 | pending | pending | seeded jobs were queued and stopped before Stage 3 |
| #35/#39/#56 MIR-op duplication | pending | pending | no variant test run |

The first unbounded Bazel attempt failed during analysis with `java.lang.OutOfMemoryError: unable to create native thread` in the session cgroup. It did not reach a proof action. A bounded attempt failed repository auto-configuration before any proof action because the isolated scope did not inherit the compiler path. Neither failure is a timing result.

## Feasibility

`Level::Dev` defaults through `compiler/cli/src/arguments.rt:526`, then `compiler/cli/rattle/src/config.rt:19` selects `Config::dev`, whose `Generator::Quick` reaches `quick::executable`. The whole-build path at `config.rt:29` selects `Config::dev_over_optimized_library`. The incremental path also branches on `Generator::Quick` in `compiler/cli/rattle/src/build.rt:90`, `build/fresh.rt:29`, `build/kept.rt:106`, and `build/jobs.rt:311`.

A baseline Stage 3 route does not require a compiler source change. `bootstrap.sh` can call `compile build/stage2/rattle build/stage3 compiler/cli/rattle` instead of `optimize`. `compile` uses `source_step`, which adds `--baseline` for each source-root `object` step. The `--baseline` rejection applies to the attempted `optimize`-with-bodies route, not to this source-root route. Because Stage 2 already uses this source-root baseline path, skipping Stage 3 and timing O3 directly from Stage 2 is the primary useful bootstrap comparison. A follow-up must measure both the skipped-Stage-3 route and the source-root feasibility route.

The quick packages also have callers outside their directories. `compiler/backend/build/BUILD.bazel`, `build/objects/BUILD.bazel`, `build/specializing/BUILD.bazel`, `build/specializing/tests/BUILD.bazel`, `passes/common/resume/BUILD.bazel`, `backend/codegen/baseline/tests/tags/BUILD.bazel`, `backend/tests/frames/BUILD.bazel`, `backend/tests/pause/BUILD.bazel`, `compiler/BUILD.bazel` suite lists, and several `build/tests/executables/*/BUILD.bazel` files reference them. The compiler CLI and verified CLI select `Config::dev` directly. These references must be removed or replaced before any deletion quest.

## Recommendation

The deletion decision remains open. Keep `quick` while the missing wall/RSS/disk/bootstrap/test measurements are collected. Option (b), splitting `rattle-prover` from `rattle-x86`, was not evaluated by this spike.
