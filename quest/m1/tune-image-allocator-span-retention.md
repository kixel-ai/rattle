# [S] Tune image::allocator span retention and batching to cut TLB shootdowns and lock contention

## Goal

Reduce `MADV_DONTNEED` TLB shootdowns (`hyperv_flush_tlb_multi`), 4 KiB page-refault churn (`do_user_addr_fault`, `unmap_page_range`, `clear_page_erms`), and allocator lock/refill CPU (`Allocator::alloc` 2.50% + `refill` 1.66% in `rattle theorem`) in [`rattle/bootstrap/image/allocator.rs`](/rattle/bootstrap/image/allocator.rs) via measured per-pool span-retention hysteresis (with a fixed worst-case retention bound) and outside-lock `madvise` batching, while preserving `PR_SET_THP_DISABLE` (zero `MADV_HUGEPAGE`), bounded peak RSS under both 27.2 GiB workstation and 126 GiB `azure-x64` cgroup caps, and byte-identical 5-stage `stage4 == stage5` bootstrap equivalence.

Non-goals: enabling `MADV_HUGEPAGE` or relaxing `PR_SET_THP_DISABLE` (explicitly rejected because AnTT sparse tables intentionally disable THP in [`antt/crates/antt-process-sys/src/lib.rs:76-82`](/antt/crates/antt-process-sys/src/lib.rs#L76-L82), [`rattle/compiler/antt-facade/src/check.rs:115-116`](/rattle/compiler/antt-facade/src/check.rs#L115-L116), [`antt/crates/antt-cli/src/lib.rs:5876`](/antt/crates/antt-cli/src/lib.rs#L5876), and [`antt/crates/antt/tests/cli_no_huge_pages.rs:12`](/antt/crates/antt/tests/cli_no_huge_pages.rs#L12)), modifying AnTT's `antt-values`/`antt-judge` `raw::release` arenas (tracked separately in [`/quest/m2/reduce-antt-machine-madvise-churn.md`](/quest/m2/reduce-antt-machine-madvise-churn.md)), or replacing `std::alloc::System` on macOS static builds ([`rattle/bootstrap/image/static/lib.rs:14-21`](/rattle/bootstrap/image/static/lib.rs#L14-L21)).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import`): ✅ create a standalone `[S]` `m1` quest for [`kixel-ai/rattle#213`](https://github.com/kixel-ai/rattle/issues/213)'s `image::allocator` `MADV_DONTNEED` TLB-shootdown and lock-contention hotspot, keeping `PR_SET_THP_DISABLE` intact and separating AnTT's kernel/evaluator `raw::release` Miri wave into `m2` (rejected: enabling `MADV_HUGEPAGE` on large arenas; bundling `antt-values`/`antt-judge` kernel edits into this bootstrap wave).

- **Root cause in [`rattle/bootstrap/image/allocator.rs`](/rattle/bootstrap/image/allocator.rs#L18-L26):**
  - `allocator.rs` never calls `munmap` directly (`mmap` allocates 64 MiB `CHUNK = 1 << 26` slabs at [`allocator.rs:22,138`](/rattle/bootstrap/image/allocator.rs#L138)), but each per-span-size `Pool` caps retained spans at `POOLED = 1 << 23` (8 MiB, [`allocator.rs:26,152-163`](/rattle/bootstrap/image/allocator.rs#L152-L163)).
  - Once `self.count * size >= POOLED`, `Pool::give` calls `madvise(start, size, DONT_NEED)` on every freed span **while holding both `OPEN[class]` (`Open::give` at [`allocator.rs:255`](/rattle/bootstrap/image/allocator.rs#L255)) and `POOLS[pool_of(size)]` locks**, combining multi-vCPU TLB shootdowns (`hyperv_flush_tlb_multi`, 9.8% host kernel CPU on 128-vCPU Hyper-V) with global lock contention on `Pool::take`/`Pool::give` and `Allocator::alloc`/`refill` ([`allocator.rs:332-360`](/rattle/bootstrap/image/allocator.rs#L332-L360)).
  - Note that `allocator.rs` is Linux-only on static builds: [`rattle/bootstrap/image/static/lib.rs:7-21`](/rattle/bootstrap/image/static/lib.rs#L7-L21) uses `std::alloc::System` on macOS to avoid pthread-mutex initialization recursion.
- **Span-retention hysteresis and outside-lock `madvise` batching ([`rattle/bootstrap/image/allocator.rs`](/rattle/bootstrap/image/allocator.rs)):**
  - Move `madvise(..., DONT_NEED)` out from under `OPEN[class]` and `POOLS[pool_of(size)]` (for example, collecting excess spans to release after dropping locks, or batching releases into a bounded deferred flush) so TLB shootdown syscalls never block competing threads in the same size class or span pool.
  - Tune per-pool span retention with a fixed high-water / low-water hysteresis bound (and batching constants `KEPT_UP_TO` / `batch`) chosen from the A/B measurements below — without adding background reclaim threads or cgroup/PSI polling to the global allocator — so worst-case retained span bytes across all `SPAN_SIZES` pools stay bounded inside 27.2 GiB workstation (`quest-gate-*.scope`) and 126 GiB `azure-x64` cgroups.
  - Keep `PR_SET_THP_DISABLE` untouched and never issue `MADV_HUGEPAGE`.
  - Extend [`rattle/bootstrap/image/allocator/tests.rs`](/rattle/bootstrap/image/allocator/tests.rs) with multi-threaded stress tests covering deferred/batched span release ordering, bounded retained-span accounting, and concurrent `refill`/`spill` without lost spans or use-after-release.
- **Paired A/B measurement & verification:**
  - Run paired A/B benchmarks (baseline vs tuned, identical inputs/host) on stdlib (`//library/core..std`) and heavy compiler theorem/verdict targets, measuring wall time, user + kernel CPU time, minor page faults (`minflt`), TLB shootdowns / `perf` `hyperv_flush_tlb_multi` share & memory PSI, peak cgroup RSS (`memory.peak` verified under both 27.2 GiB and 126 GiB cgroup caps), and proof-verdict equivalence. Record the host/hypervisor topology alongside the numbers and do not generalize Hyper-V IPI costs blindly to bare-metal x86-64 or ARM64 — keep only changes that demonstrably improve wall/CPU time without regressing peak RSS or bare-metal/ARM64 workloads.
  - Because [`rattle/bootstrap/image/allocator.rs`](/rattle/bootstrap/image/allocator.rs) matches `rattle/bootstrap/*` in [`scripts/rattle-proofs.sh:70`](/scripts/rattle-proofs.sh#L70), run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, run `rattle/bootstrap/check-static.sh` (`bootstrap-static`) on Linux (`x86_64` and `aarch64`) and macOS, run `allocator` unit tests, and run `quest test --tier gate` with zero new axioms.

## Related

- [`kixel-ai/rattle#213`](https://github.com/kixel-ai/rattle/issues/213) - profile-guided CPU & kernel sinks audit identifying `hyperv_flush_tlb_multi`, 4 KiB page-fault churn, and `image::allocator` overhead
- [Reduce per-task MADV_DONTNEED and MADV_POPULATE_WRITE churn in antt-values and antt-judge](/quest/m2/reduce-antt-machine-madvise-churn.md) - follow-up `m2` quest gated on re-profiling remaining `madvise` churn after this quest lands
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - establishes the 27.2 GiB workstation cgroup RSS bounds that span retention must respect
- [Fix Bazel NixOS portability, overflow-checks, thread scheduling, lemmas_test, and tool gates](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - wires `//bootstrap/image:allocator_test` into `quest.toml`

## Hosts

- linux
- x86_64 - runs paired A/B perf/RSS/faults benchmarks, 5-stage seeded `./bootstrap.sh <seed>` (`stage4 == stage5`), `rattle/bootstrap/check-static.sh`, and `quest test --tier gate`
- aarch64 - verifies `rattle/bootstrap/check-static.sh` (which builds `allocator.rs`) on Linux ARM64
- macos - verifies `rattle/bootstrap/check-static.sh` remains green (`std::alloc::System` path)
