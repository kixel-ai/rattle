# [M] Break AnTT's 8-core scaling wall (concurrent loading, lock-free term-table growth, and body parallelism)

## Goal

Eliminate the lock contention, stop-the-world pauses, false sharing, and memory-threshold cliffs that cause AnTT's parallel checking to **degrade 1.5–1.8× past 8–16 threads** ([`antt/docs/parallelism.md`](/antt/docs/parallelism.md)) and forced hardcoded thread caps (`MAX_DEFAULT_THREADS = 8` in [`antt/crates/antt-text/src/pool.rs:299`](/antt/crates/antt-text/src/pool.rs#L299), `contracts=2 / theorem=5 / verdict=5` in [`rattle/bazel/proofs.bzl:37-41`](/rattle/bazel/proofs.bzl#L37-L41)): (1) replace the single global `Rack(Mutex<(Option<Loader>, OpenedLate)>)` ([`antt/crates/antt-elab/src/session/walks.rs:10,47`](/antt/crates/antt-elab/src/session/walks.rs#L10-L47)) and `keeps_the_loader_till` 4× hoarding ([`checking.rs:1137,5147`](/antt/crates/antt-elab/src/session/checking.rs#L5147)) with concurrent read-only/sharded by-need loading, (2) replace the 32-lock stop-the-world single-threaded `Terms::reserve` rehash in [`antt/kernels/judge/src/term.rs:668-704`](/antt/kernels/judge/src/term.rs#L668-L704) and [`antt/crates/antt-values/src/term.rs:897-908`](/antt/crates/antt-values/src/term.rs#L897-L908) (including `antt-values`'s missing `growing` lock, in-lock page-faulting, and hardware `div` `% wider.len()` per probe) with power-of-two sharded/lock-free table growth, (3) break global `Client::sending: Mutex<()>` ([`antt/crates/antt-text/src/door/client.rs:64,270-294`](/antt/crates/antt-text/src/door/client.rs#L64)) + per-item `RwLock::write` contention + single-`Load` `Pool` serialization ([`antt/crates/antt-text/src/pool.rs:142-145`](/antt/crates/antt-text/src/pool.rs#L142-L145)) and cache-line-pad `antt/kernels/proved/store/src/pool.rs` `Mutex<Shard>` arrays, and (4) fix `lend_to_bodies`'s `free_mem / (jobs + 1) >= 1 GiB` cliff ([`antt/crates/antt-elab/src/session/options.rs:879,966`](/antt/crates/antt-elab/src/session/options.rs#L966)) and `ahead.rs`'s double signature elaboration & synchronous `settle()` barriers ([`ahead.rs:360-396`](/antt/crates/antt-elab/src/session/ahead.rs#L360-L396)).

Hardware-limit target: achieve **near-linear Amdahl scaling from 1 → 8 → 16 → 24/32 cores** on `//library/core`, `//library/std`, `//compiler/proving/proof-terms`, and `antt check` (eliminating the 1.5–1.8× high-thread slowdown and keeping lock-wait time `<5%` of wall time at 24–32 threads) — verified with ≥5 alternating A/B `quest gate` trials across thread counts `1, 4, 8, 16, 24/32`.

Non-goals: disabling `parallel_oracle` determinism (multi-threaded runs must produce byte-identical outputs, digests, and step counts to single-threaded runs), tuning `rattle/bootstrap/image/allocator.rs` (owned by [PR `#223`](https://github.com/kixel-ai/rattle/pull/223)), or bypassing cgroup CPU/RAM boundaries.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` root-cause physics audit): ✅ fix AnTT's concrete concurrency bottlenecks (`Rack`, 32-lock `Terms::reserve`, `Client::sending`, single-`Load` `Pool`, `lend_to_bodies` 1 GiB/core cliff, and `ahead.rs` double signatures) so 24–128 core hosts actually scale instead of capping AnTT at 2–8 threads (rejected: keeping `MAX_DEFAULT_THREADS = 8` and low Bazel thread caps permanently).

- **Step 0 — Thread-scaling curve & lock-contention profile (`1, 4, 8, 16, 24/32` threads):**
  - Profile wall time, CPU utilization, `futex` wait time (`perf trace` / `perf lock` / `perf record`), and peak RSS at `j = 1, 4, 8, 16, 24` (and `32` on `azure-x64`) on `//library/core`, `//library/std`, `//compiler/proving/proof-terms`, and `antt/port/seplogic`.
  - Quantify exact wait shares attributable to `Rack::take`, `Terms::reserve`, `Client::sending`/`opens`/`sent`, `Pool` `State::load`, and `ahead.rs` `settle()` barriers.
  - Freeze a repeatable scaling-curve harness for ≥5 alternating A/B `quest gate` trials.
- **1. Concurrent sharded/read-only `by_need::Loader` replacing single global `Rack` ([`antt/crates/antt-elab/src/session/walks.rs:10-96`](/antt/crates/antt-elab/src/session/walks.rs#L10-L96), [`checking.rs:1137,5147`](/antt/crates/antt-elab/src/session/checking.rs#L5147)):**
  - Split immutable read-only `.oantt`/`.iantt` decoding and parsing from shared session-table installation so multiple `antt-walk` threads decode and prepare needed items concurrently without blocking behind one `Rack` mutex or `keeps_the_loader_till` 4× hoarding; serialize only minimal pointer/table publication (per-module or sharded locks).
- **2. Power-of-two sharded/lock-free `Terms` table growth replacing 32-lock stop-the-world rehash ([`antt/kernels/judge/src/term.rs:203,668-704`](/antt/kernels/judge/src/term.rs#L668-L704), [`antt/crates/antt-values/src/term.rs:897-908`](/antt/crates/antt-values/src/term.rs#L897-L908)):**
  - Partition `Terms` hash buckets into independent power-of-two shards (keyed by top hash bits) that grow **individually** without acquiring all 32 doors at once — or use tiered lock-free `AtomicIndex` (matching `antt-appendvec/src/index.rs`) with zero stop-the-world pauses.
  - Fix `antt-values/src/term.rs:897-908` immediately: enforce power-of-two capacities (bitmask `& mask` instead of hardware `div` `% wider.len()` on every probe), pre-allocate/fault outside locks, and eliminate the thundering herd on `doors[0].write()`.
- **3. Remove `Client::sending` / `Pool` serialization & shard false sharing ([`antt/crates/antt-text/src/door/client.rs:64,270-294`](/antt/crates/antt-text/src/door/client.rs#L64), [`antt/crates/antt-text/src/pool.rs:142-156`](/antt/crates/antt-text/src/pool.rs#L142-L156), [`antt/kernels/proved/store/src/pool.rs:10-96`](/antt/kernels/proved/store/src/pool.rs#L10-L96)):**
  - Replace global `Client::sending: Mutex<()>` with per-item/sharded admission coordination (allowing independent trusted sub-DAGs to serialize and cross `Door::exchange` concurrently) and replace coarse `RwLock` writes on `opens`/`sent` with lock-free/sharded atomic maps.
  - Allow `Pool` to serve concurrent `Load`s (or share one work-stealing thread pool across concurrent checks) instead of serializing a second caller behind `State::load: Option<Load>`, and align `proved/store/src/pool.rs` `Mutex<Shard>` entries to 64/128-byte cache lines to eliminate false sharing.
- **4. Fix `lend_to_bodies` memory cliff & `ahead.rs` double signatures ([`antt/crates/antt-elab/src/session/options.rs:878-879,953-969`](/antt/crates/antt-elab/src/session/options.rs#L966), [`ahead.rs:349-396`](/antt/crates/antt-elab/src/session/ahead.rs#L349-L396)):**
  - Base `lend_to_bodies` and `have_room_beside` on actual active working-set headroom rather than `free_mem / (jobs + 1) >= 1 GiB` (which shuts off body parallelism entirely on 32–64 core machines with <33–65 GiB free RAM).
  - Pass the already-elaborated signature from the walk thread into the promised body helper in `ahead.rs` instead of elaborating every promised signature twice, and settle only the specific promised dependencies cited by a declaration instead of draining all `A_ROUND` promises on unrelated declarations.
- **Crutch-retirement triggers:**
  - Re-calibrate and raise `MAX_DEFAULT_THREADS` ([`antt/crates/antt-text/src/pool.rs:299`](/antt/crates/antt-text/src/pool.rs#L299)), `MOST_UNDER_WAY` / `jobs.min(64)` ([`walks.rs:286,345`](/antt/crates/antt-elab/src/session/walks.rs#L286)), and `_MOST_PROCESSORS` (`contracts`/`theorem`/`typing`/`verdict` caps in [`rattle/bazel/proofs.bzl:37-41`](/rattle/bazel/proofs.bzl#L37-L41)) strictly based on the new measured scaling curve!
- **Verification:**
  - Run `parallel_oracle` (verifying 1-thread vs N-thread identical outputs, digests, and step counts), full `antt/devloop.sh`, Miri (`antt/tools/miri/check.sh`), `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier gate` with zero new axioms.

## Related

- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - fixes `proofs.bzl` `min`/`max` thread inversion; this quest raises the underlying AnTT scaling ceiling
- [Fix AnTT kernel races, antt-values safe-Rust UB, antt-proved wire panics, and antt-meter fail-open](/quest/m2/harden-antt-judge-proved-values-and-meter.md) - sibling concurrency correctness work in `antt-judge` and `antt-values`
- [PR #223](https://github.com/kixel-ai/rattle/pull/223) - sibling `allocator.rs` lock/madvise and `dev.bzl` thread-capping work

## Hosts

- linux
- x86_64 - benchmarks 1..32-thread scaling curves on 24-core workstation and `azure-x64`, runs Miri, full `antt/devloop.sh`, and `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh`
