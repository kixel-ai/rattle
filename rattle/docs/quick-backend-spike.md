# Quick backend retirement spike

Measured on `azure-x64` (`x86_64-linux`), checkout `068ff45b8`, 2026-12-28.

## Static inventory

The two directories contain 3,280 tracked files, 610,243 tracked lines, and 27.96 MiB of tracked source. The backend contains 2,341,681 tracked lines, so the directories are 26.06% of `rattle/compiler/backend/` by tracked lines.

`bazel query 'deps(//compiler:proved)'` returns 27,471 labels. 2,907 labels (10.58%) are under `backend/codegen/quick` or `backend/passes/quick-specialize`. `bazel query 'deps(//compiler:verdicts)'` returns 25,563 labels. 2,713 labels (10.61%) are under those directories. These are dependency-closure counts, so they bound the removable target surface rather than claiming all labels are independently executed proof actions.

## Measurements

| Metric | Current quick tree | Baseline-route variant | Method/status |
| --- | ---: | ---: | --- |
| tracked source | 610,243 lines / 27.96 MiB | same | `git ls-files`, `git grep`, `stat` |
| proved dependency closure | 2,907 / 27,471 labels | pending | `bazel query` |
| verdict dependency closure | 2,713 / 25,563 labels | pending | `bazel query` |
| `//compiler:proved` wall/RSS | pending | pending | full gated test was queued/blocked by host resource pressure |
| `//compiler:verdicts` wall/RSS | pending | pending | full gated test was queued/blocked by host resource pressure |
| Stage 3 → Stage 4 | pending | pending | seeded bootstrap jobs queued |

The first unbounded Bazel attempt failed during analysis with `java.lang.OutOfMemoryError: unable to create native thread` in the session cgroup. It did not reach a proof action. A second attempt was bounded to one loading thread, one action, 4 GiB Bazel heap, and a 12 GiB systemd scope, but repository auto-configuration failed because that isolated scope did not inherit `PATH`; no result was counted. The measurement rows above intentionally remain pending instead of substituting those failures for timings.

The existing seeded bootstrap log for the same compiler family reports 35m37s before cancellation after 170/308 tests, and its control bootstrap reports matching Stage 4 and Stage 5 output. That run is not used as a quick-vs-baseline timing because it was interrupted and did not cover the target checkout’s full proof suite.

## Feasibility and recommendation

The current source has three relevant paths. `Level::Dev` selects `Config::dev`, whose `Generator::Quick` calls `quick::executable`. `Level::Baseline` selects `Config::baseline`, and `objects::compile` maps that generator to `Policy::with_exposed(0)`, so per-crate object builds still compile through the specializer with zero fuel. Stage 3 calls `optimize`, which writes bodies and then optimized objects. Passing `--baseline` to that object step is rejected because it expects source roots, so a valid baseline Stage 3 transition requires changing the source-level config and recompiling the compiler before Stage 3.

The static result supports a follow-up deletion investigation, but this spike does not justify deletion yet. The immediate next quest should implement the source-level baseline Stage 3 variant, run alternating gated measurements for both proof suites and Stage 3/4, and verify the codec SIMD, crypto SIMD, and relaxed-atomic test surfaces. Keep `quick` until those measurements are complete. Splitting `rattle-prover` from `rattle-x86` is not supported by this spike's data.
