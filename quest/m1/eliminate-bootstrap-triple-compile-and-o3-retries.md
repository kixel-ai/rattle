# [S] Eliminate bootstrap triple-compile, single-threaded link/O3 tail latency, and whole-crate O3 retries

## Goal

Remove three concrete, root-cause CPU and I/O wastes in Rattle's bootstrap driver, compiler CLI, and optimizing build loop without adding caches or caps: (1) collapse per-crate `interface` + `codegen-interface` + `object`/`bodies` triple front-end compilation into a single interface pass (using existing `--codegen-output`) and stop recomputing both interfaces inside `object`/`mir`, (2) pass bounded `--threads` to `link` and `optimize_crate` and eliminate $O(N^2)$ transitive `.bodies` fan-in so multi-core hardware saturates instead of stalling on single-core `proof-terms`/`simplify` tail latency, and (3) replace `optimize.rt`'s whole-crate `outgrown` retry loop (which re-optimizes every function in a crate whenever a single function hits `outgrown`) with per-function fallback/retry.

Hardware-limit target: cut cold crate front-end process count from **3× to ≤2×** (targeting 1× front-end parse/typecheck per crate), cut single-crate tail latency on `optimize`/`link` toward multi-core Amdahl scaling across available cores, eliminate $O(N^2)$ `.bodies` file opens across the ~200-crate compiler graph, and cut O3 `outgrown` retry work from $O(\text{crate})$ to $O(\text{outgrown functions})$ — verified with ≥5 alternating A/B `quest gate` trials keeping only measured wins.

Non-goals: adding new compiler/Bazel/PGO caches or CI tier splits (tracked in [PR `#201`](https://github.com/kixel-ai/rattle/pull/201) and [PR `#233`](https://github.com/kixel-ai/rattle/pull/233)), tuning `rattle/bootstrap/image/allocator.rs` (tracked in [PR `#223`](https://github.com/kixel-ai/rattle/pull/223)), reducing `LONGEST_ITEM` or parallelizing `build_image` (tracked in [PR `#206`](https://github.com/kixel-ai/rattle/pull/206)), reworking `o3_worker`'s bounded per-thread reused `Worker::fresh` tables (`zeroed.rt`), or weakening 5-stage byte-identical `stage4 == stage5` bootstrap verification.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` root-cause physics audit): ✅ plan all 8 parallel root-cause physics-limit quests (`1 m1 + 7 m2`) targeting hardware limits in cycles, bandwidth, cores, and RSS with zero overlap on open PRs, keeping existing operational OOM/cache quests untouched while attaching explicit crutch-retirement triggers (rejected: top-4 subset only; dropping existing maintainer-planned cache/cap quests mid-flight).

- **Step 0 — Profiled baseline & repeatable hillclimb harness:**
  - Freeze a repeatable cold-cache benchmark harness (`--remote_cache=""`, `--disk_cache=""`, empty `RATTLE_DEV_CACHE`) measuring: (a) cold `./bootstrap.sh --dev` 209-crate compile wall time, CPU-seconds, process count, and `memory.peak`; (b) Stage-4 `-O3 --profile` `optimize` + `link` wall time, per-core utilization (`perf stat` / `below`), total `.bodies` bytes read, `outgrown` retry counts, and `memory.peak`.
  - Run ≥5 alternating A/B trials via `quest gate` per change, emitting metric + errors + work count; revert any sub-change that does not beat noise.
- **1. Eliminate triple per-crate front-end work ([`rattle/bootstrap/steps.sh:661-674`](/rattle/bootstrap/steps.sh#L661-L674), [`rattle/bootstrap-dev.sh:143-155`](/rattle/bootstrap-dev.sh#L143-L155), [`rattle/compiler/cli/src/steps.rt:26-44,120-160`](/rattle/compiler/cli/src/steps.rt#L26-L44)):**
  - Today `compile()` in [`steps.sh:667-671`](/rattle/bootstrap/steps.sh#L667-L671) and [`bootstrap-dev.sh:143-150`](/rattle/bootstrap-dev.sh#L143-L150) spawn **3 separate `rattle` processes per crate** (`interface`, `codegen-interface`, and `object`/`bodies`), even though [`steps.rt:26-44`](/rattle/compiler/cli/src/steps.rt#L26-L44) already supports `--codegen-output` to emit both interfaces in one session — and `mir()` / `object()` at [`steps.rt:126,141`](/rattle/compiler/cli/src/steps.rt#L126-L141) call `with_own_versions()` to recompute both interfaces a **third** time!
  - Switch `steps.sh` and `bootstrap-dev.sh` to single-pass `interface --codegen-output` (eliminating ~200 redundant front-end processes per stage), and allow `object`/`bodies` to consume the already-emitted own `.interface`/`.codegen-interface` (or emit them alongside `bodies`/`object` in one session when inputs match) without recomputing `interface_items` and `codegen_interface` from scratch.
- **2. Eliminate single-threaded `link`/`optimize` tail latency & $O(N^2)$ `.bodies` fan-in ([`rattle/bootstrap/steps.sh:638-648,684-704,751-757`](/rattle/bootstrap/steps.sh#L684-L704), [`rattle/compiler/cli/rattle/src/main.rt:104-110`](/rattle/compiler/cli/rattle/src/main.rt#L104-L110)):**
  - Today `step()` never passes `--threads`, so `link` and every `optimize_crate` run 1-threaded (`main.rt:104-110`), leaving 23–127 cores idle during `link` and during the long tail of `proof-terms`/`simplify`. Pass cgroup-aware `--threads` to `link` and balance per-crate `--threads` × concurrent `optimize_crate` jobs (prioritizing heavy tail crates first by critical-path/size) so core utilization approaches hardware core count without exceeding cgroup RAM.
  - Replace [`optimize_crate`](/rattle/bootstrap/steps.sh#L697-L703)'s $O(N^2)$ transitive `.bodies` argument list (passing all transitive dependency `.bodies` to every crate) with direct/reachable inlining inputs or a shared read-only `.bodies` index/manifest so total `.bodies` opens and reads scale linearly in the crate graph rather than quadratically.
- **3. Replace whole-crate `outgrown` re-optimization retry with per-function fallback ([`rattle/compiler/backend/build/objects/src/optimize.rt:58-75`](/rattle/compiler/backend/build/objects/src/optimize.rt#L58-L75)):**
  - Today `attempt()` loops over `attempt_once()` and re-optimizes the **entire crate** from scratch whenever any single function triggers `outgrown`.
  - Retain already-compiled non-outgrown functions across retries and re-run only the outgrown function(s) with their fallback/reduced-inlining configuration so one complex function never multiplies the crate's O3 compile time by 2–3×.
- **Crutch-retirement triggers:**
  - Re-measure `bootstrap/steps.sh` peak RSS and cold build wall time after landing; shrink or retire unnecessary `optimize()` concurrency caps and document whether `RATTLE_DEV_CACHE` remains needed on fast workstations in [`rattle/docs/bootstrap-spike.md`](/rattle/docs/bootstrap-spike.md).
- **Verification:**
  - Because this touches `rattle/bootstrap/steps.sh` and `rattle/compiler/cli/src/steps.rt`, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux` (per [`AGENTS.md`](/AGENTS.md)), update [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if CLI flags change, and run `quest test --tier gate` with zero new axioms or `unproved` modules.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - coordinates bounded `compile()`/`optimize()` parallelism in `rattle/bootstrap/steps.sh`
- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - sibling `bootstrap-dev.sh` / `steps.sh` work (PR `#201`)
- [PR #206](https://github.com/kixel-ai/rattle/pull/206) - sibling `compiler-o3-and-cli-quick-wins` (`LONGEST_ITEM` 80→15, lazy `.rti`) and `parallel-bootstrap-lto-image`
- [PR #223](https://github.com/kixel-ai/rattle/pull/223) - sibling `image::allocator` span-retention tuning
- [PR #233](https://github.com/kixel-ai/rattle/pull/233) - sibling CI caching/tiering quests that become lower-value as cold bootstrap gets faster

## Hosts

- linux
- x86_64 - runs paired A/B cold bootstrap & O3 benchmarks, pre-change seeded 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`), and `quest test --tier gate`
