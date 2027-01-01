# [M] Fix AnTT kernel races, antt-values safe-Rust UB, antt-proved wire panics, and antt-meter fail-open

## Goal

Close five concrete soundness, memory-safety (UB), concurrency, and deserialization/limit bugs in AnTT's low-level kernel and runtime crates (`antt-judge`, `antt-proved`, `antt-proved-store`, `antt-values`, `antt-meter`, `antt-formats`) not covered by existing `m2` AnTT quests: `bind_sort`/`bind_op` concurrency races in `antt-judge`, unsound safe `pub fn` APIs in `antt-values/src/raw.rs`, fail-open cgroup memory fallback in `antt-meter`, `antt-proved` wire varint/count overflow panics + `hint.rs` `u32` truncation + global panic-hook race + `parts.rs` malformed payload bugs, and `antt-judge` `Limit::Bytes` retry cache-consistency (`C113`).

Non-goals: duplicating [`/quest/m2/antt-cache-soundness.md`](/quest/m2/antt-cache-soundness.md) (`C93`/`C104`/`C117`/`C125`), [`/quest/m2/antt-deserialization-and-security-hardening.md`](/quest/m2/antt-deserialization-and-security-hardening.md) (`books.rs`/`grammar.rs`/`serde_json`/symlinks/`x86-run`), or [`/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md`](/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md) (elaborator/matcher/mount).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ group AnTT's low-level kernel, raw memory, wire decoder, and memory-meter bugs into one cohesive `[M]` `m2` quest separate from the elaborator/tactic quest so kernel/UB/wire hardening lands cleanly without conflicting with PR `#45`/`#48`/`#49` (rejected: leaving safe-Rust aliasing UB in `antt-values`, concurrent `bind_sort`/`bind_op` races in `antt-judge`, and fail-open cgroup OOM bypass in `antt-meter` unfixed).

- **1. Fix `bind_sort` & `bind_op` TOCTOU / data races in `antt-judge` ([`antt/kernels/judge/src/bind.rs:68-127`](/antt/kernels/judge/src/bind.rs#L68-L127)):**
  - Today concurrent `Door`s sharing a `Globals` can both pass `g.sort_of(x).is_some()` and race into `g.bound[x as usize].get_or_init(|| d)` (silently discarding the loser's `d` while returning `Ok(())`), or both pass `Relaxed` checks in `bind_op` and bind two different definitions to the same native op (or overwrite `def.native`) with no synchronization.
  - Serialize `bind_sort` and `bind_op` under a `Mutex` on `Globals` (or use `OnceLock::set(d).is_ok()` + `AcqRel` CAS / `fetch_or` rollback on conflict) and add a multi-threaded `Door` concurrency regression test.
- **2. Close unsound safe `pub fn` APIs in `antt-values/src/raw.rs` ([`antt/crates/antt-values/src/raw.rs:202-246,483-513`](/antt/crates/antt-values/src/raw.rs#L202-L246)):**
  - Unlike [`antt/kernels/judge/src/raw.rs`](/antt/kernels/judge/src/raw.rs) (which marks equivalent methods `pub unsafe fn`), `antt-values/src/raw.rs` exposes `Words::lay` (writes through `&self`/`&Chunk` and returns `&[u32]`—immediate safe-Rust aliasing UB on two calls), `Words::take`, `Words::take_back` (`madvise(MADV_DONTNEED)`/`MADV_FREE`), and `Words::cell` (`&AtomicU32` aliasing non-atomic reads) as safe `pub fn`. Also `Lent::lend` (`raw.rs:483-513`) unconditionally resets the thread-local pointer to `None` on drop instead of restoring the previous pointer.
  - Mark `lay`, `take`, `take_back`, and `cell` as `pub unsafe fn` (or `pub(crate) unsafe fn`) with explicit `# Safety` invariants matching `antt-judge/src/raw.rs`, and make `Lent::lend`'s guard save/restore the previous TLS pointer so nested calls are safe.
- **3. Fix fail-open cgroup memory accounting in `antt-meter` ([`antt/crates/antt-meter/src/lib.rs:212-236,284`](/antt/crates/antt-meter/src/lib.rs#L212-L236)):**
  - When `self.stat` is absent or fails to read (`lately.or_else(now)` returns `None`), `Group::leaves` executes `return least` (the host's full free memory!) instead of failing closed to `least.min(unused)` (`reclaimable = 0`), completely ignoring the cgroup memory cap and triggering OOM kills instead of `Limit::Memory`.
  - Fail closed to `least.min(unused)` whenever `memory.stat` cannot be read, and consider taking `min(memory.max, memory.high)` when both are numeric in `opened()`. Add unit tests for missing/unreadable `memory.stat` and `memory.high`.
- **4. Harden `antt-proved` wire decoder, `antt-proved-store`, and `antt-formats/src/parts.rs` ([`antt/kernels/proved/kernel/src/wire.rs:81-120,183-188`](/antt/kernels/proved/kernel/src/wire.rs#L81-L120), [`antt/kernels/proved/store/src/hint.rs:116`](/antt/kernels/proved/store/src/hint.rs#L116), [`antt/kernels/proved/src/lib.rs:165-182`](/antt/kernels/proved/src/lib.rs#L165-L182), [`antt/crates/antt-formats/src/parts.rs:108-117,183-189,365-374`](/antt/crates/antt-formats/src/parts.rs#L108-L117)):**
  - In `antt/kernels/proved/kernel/src/wire.rs` (keeping code Aeneas-translatable for the proved kernel): bound LEB128 `uint` to at most 10 bytes (`scale <= 1 << 56`, final byte `<= 1`) so 10+ byte varints reject cleanly with `NO_FRAME` instead of panicking with `u64` overflow (`Said::Broke`); bound `2 * pairs` in `level` and collection counts (`list`, `text`, `payload`, `texts`, `labeled`, `tele`, `teles`, `all_fields`, `all_cons`, `skip_uint`) against remaining input bytes.
  - In `antt/kernels/proved/store/src/hint.rs:116`, check `u32::try_from(n)` (failing cleanly before `2^32` can truncate to sentinel `0`). In `antt/kernels/proved/src/lib.rs:165-182`, eliminate the process-global `std::panic::take_hook`/`set_hook` race during lazy `OVERFLOW_PANICS` probing (e.g., use a dedicated `catch_unwind` without swapping the process panic hook, or a build/test check).
  - In `antt/crates/antt-formats/src/parts.rs`: reject `more > 2` in `go_through_rests`, check `rem.is_empty()` in `Lying::row_hashes` instead of dropping trailing bytes from `.as_chunks::<32>().0`, and parse `children` via JSON rather than raw substring `"\"children\":[\""` in `children_listed`.
- **5. Fix `antt-judge` `Limit::Bytes` retry cache-consistency (`C113`, [`antt/kernels/judge/src/conv.rs:902-940`](/antt/kernels/judge/src/conv.rs#L902-L940), [`antt/kernels/judge/src/door.rs:341-352`](/antt/kernels/judge/src/door.rs#L341-L352)):**
  - When Run 1 exits with `Limit::Bytes` and Run 2 succeeds with the alternate `for_good = true` / `dies = true` strategy, `door.rs` returns plain `Said::Yes`, causing the cache to stamp `.oantt` valid for all `memory_limit >= M` even though higher memory stays in Run 1 and fails with `Limit::Steps`.
  - Either propagate a `steered_by_bytes` / `alone` flag on `Said::Yes` so the cache records `bytes_alone`, or stop retrying with the alternate strategy on `Limit::Bytes`.
- **Verification:**
  - Add unit/fuzz regression tests for concurrent `bind_sort`/`bind_op`, `antt-meter` unreadable `memory.stat`, 10-byte overflowing varints and huge `pairs` in `antt-proved`, malformed `parts.rs` rests/row_hashes/spaced-JSON `children`, and `C113` `Limit::Bytes` cache consistency; verify `antt-values` passes Miri on `raw.rs` tests.
  - Run `antt/devloop.sh --landing`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier pr` / `gate` with zero new axioms.

## Related

- [Close AnTT mount symlink (E289) and open elaborator/matcher bugs (R74, R129, R73, C127)](/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md) - companion `m2` AnTT elaborator/matcher audit quest
- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - sibling `m2` AnTT cache soundness quest (PR `#45`)
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - sibling `m2` AnTT deserialization quest (PR `#49`)

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, `check-static.sh`, and `rattle-proofs`
- macos - verifies `rattle/bootstrap/check-static.sh`
