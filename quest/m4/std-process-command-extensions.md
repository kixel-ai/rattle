# [M] Extend std::process::Command with current_dir, portable handles, process-group teardown, RLIMIT_CORE=0, wait_timeout, and rusage

## Goal

Extend PR `#36`'s hosted `calls_with_children` MIR boundary and `std::process::{Command, Child}` with `current_dir`, portable opaque child handles and runtime-abstracted null streams (removing Linux `pidfd` and hardcoded `/dev/null` leaks from `Command`/`Child` and removing `"spawn_child"` from POSIX `Table.antt:is_like_openat`), atomic process-group/job-object isolation and parameterized `kill_group(Signal)` (`setpgid`/`killpg` with parent-PGID and post-reap refusal), `RLIMIT_CORE=0` (`disable_core_dumps`), `wait_timeout(Duration)`, and per-child `rusage` (`wait4`) with OS-unit-normalized `max_rss_bytes` and explicit direct-child accounting docs—closing `#237` and folding in `#251` (closed as duplicate of `#237`) with zero new axioms.

Non-goals: admitting raw `wait4`, `waitid`, `kill`, `pidfd_send_signal`, or `setpgid` into native `linux_calls` (explicitly excluded at [`rattle/logic/linux/calls/src/Calls.antt:580-585`](/rattle/logic/linux/calls/src/Calls.antt#L580-L585) to preserve Rattle's single-process native x86-64 refinement theorem), exposing general `fork()` or pre-`exec` user callbacks, implementing the companion `kixel-ai/rattle2` `hosted.c` runtime directly inside this repo (tracked via `rattle2` follow-up), or adding arbitrary inherited non-stdio fds beyond stdin/stdout/stderr (can be evaluated separately if needed later).

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#237`, folding in `#251`): ✅ consolidate `#237` and `#251` (plus `#242`'s process-group supervision overlap) into one cohesive `[M]` `m4` quest sequenced directly after PR `#36` (`quest/m4/std-process-command.md`) so the hosted `Children.antt` ABI evolves once cleanly, incorporating `#251`'s parameterized `kill_group(Signal)` and unit-normalized `max_rss_bytes` (alternatives: splitting `#237` and `#251` into two quests rejected as causing 100% file overlap and duplicate `rattle2` `hosted.c` ABI churn; admitting raw `wait4`/`setpgid`/`kill`/`pidfd_send_signal` into `Calls.antt` rejected as violating `Calls.antt:580-585` and `DETAILS.md` and breaking macOS/Windows portability; maintaining ad-hoc C `process.c` shims per downstream repo rejected as duplicating unverified FFI).

- **1. Portable opaque child handles & null streams (`rattle/logic/linux/calls/src/Children.antt`, `signatures/src/Children.antt`, `Table.antt`):**
  - PR `#36` currently ties `Command` to Linux internals: `Stdio::null()` opens `b"/dev/null\0"` directly via `linux::openat`, `Child` stores a raw `OwnedFd` closed via POSIX `close(2)`, and `Table.antt` places `"spawn_child"` in `is_like_openat`.
  - Replace the `OwnedFd` child token with an opaque child handle closed via an explicit hosted `close_child(handle)` call, and remove `"spawn_child"` from `is_like_openat` in [`rattle/logic/linux/descriptors/src/Table.antt:36-41`](/rattle/logic/linux/descriptors/src/Table.antt#L36-L41) so macOS pid-token handles and Windows `HANDLE`s never collide with POSIX descriptor numbers in `Table.antt`.
  - Pass an explicit stream-disposition / null-stream sentinel to `spawn_child` so the hosted runtime opens `/dev/null` (Unix) or `NUL` (Windows) instead of hardcoding `b"/dev/null\0"` inside `library/std/src/process/command.rt`.

- **2. `current_dir`, atomic process-group isolation, `RLIMIT_CORE=0`, and parent-death kill:**
  - Extend `spawn_child` with:
    - Optional NUL-terminated `current_dir` path (validating no interior NULs and rejecting invalid paths cleanly with `io::Error` rather than panicking).
    - An explicit spawn option bitmask (`NEW_PROCESS_GROUP`, `DISABLE_CORE_DUMPS` setting `RLIMIT_CORE = 0`, and `KILL_ON_PARENT_DEATH` where supported on the host OS).
  - Add `Command::current_dir(&mut self, dir: ...)`, `Command::new_process_group(&mut self, enabled: bool)`, and `Command::disable_core_dumps(&mut self, enabled: bool)` (plus parent-death-kill opt-in if exposed).
  - Add a safe narrow `pub enum Signal { Terminate, Interrupt, Kill }` (corresponding to `SIGTERM`, `SIGINT`, `SIGKILL`, or platform job-object termination) and `Child::kill_group(&mut self, signal: Signal) -> io::Result<()>` backed by `kill_child_group(handle, signal)`:
    - Encode the strict hosted trust invariants in `Children.antt` and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md): on Unix, the hosted runtime must call `setpgid(0, 0)` in the child *and* `setpgid(child_pid, child_pid)` (ignoring `EACCES`/`ESRCH`) in the parent before returning from `spawn_child`, record the owned PGID (or Windows Job Object) on the child handle, **refuse** to signal if PGID ownership was not established or equals the parent's own PID/PGID, and return an explicit `Err` (never a silent `Ok(())` no-op) if `kill`/`kill_group` is called after the leader has already been reaped.
    - Because reaping the leader releases its PID/PGID for kernel reuse while grandchildren may still be running, keep `kill_group` valid while the child leader is still unwaited (including after it exits as a zombie, before `wait()`/`try_wait()` reaps it) and document (or provide a `reap_and_kill_group` / `kill_group_before_wait` ordering helper) that supervisors tearing down a process group with surviving grandchildren must call `kill_group` before reaping (or check `kill_group`'s explicit post-reap error rather than assuming `Ok(())` signaled grandchildren).

- **3. `wait_timeout(Duration)` and unit-normalized per-child `rusage` (`WaitUsage`):**
  - Extend `wait_child` (or add `wait_child_usage`) with:
    - Bounded timeout support for `Child::wait_timeout(&mut self, timeout: Duration) -> io::Result<Option<ExitStatus>>` (returning `Ok(None)` on timeout without reaping or losing the child handle).
    - Optional fixed-size output struct `WaitUsage { pub user_time: Duration, pub system_time: Duration, pub max_rss_bytes: u64 }` (exposed via `Child::wait_with_usage` / `try_wait_with_usage` / `wait_timeout_with_usage` returning `(ExitStatus, WaitUsage)`).
  - Normalize `max_rss_bytes` to **bytes** at the hosted runtime boundary (Linux `wait4` reports `ru_maxrss` in KiB while macOS reports bytes; Windows reports `PROCESS_MEMORY_COUNTERS::PeakWorkingSetSize` in bytes) so callers never face silent 1024x unit drift across OSes.
  - Explicitly document `wait4` accounting scope on `WaitUsage` and in [`rattle/library/std/README.md`](/rattle/library/std/README.md) / [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md): per-child `rusage` covers the direct child and any grandchildren the child itself reaped, **not** unwaited grandchildren left running in the process group.

- **4. Cross-repo coordination, tests, and verification:**
  - Keep `calls_with_children` strictly behind PR `#36`'s hosted MIR boundary (preserving native single-process x86-64 refinement) and file/update the companion `kixel-ai/rattle2` `hosted.c` issue (`rattle2#597`) in the same PR's `## Follow-ups` with the exact ABI delta.
  - Add proved unit/contract tests for `Command` argument/path NUL rejection, `Signal` encoding, `WaitUsage` normalization, and opaque handle lifecycle (including drop-after-wait, drop-without-wait, and post-reap `kill_group` returning `Err`), plus hosted integration tests exercising `current_dir`, `new_process_group` + `kill_group(Signal::Terminate)` / `Signal::Kill` tearing down a child that spawns a grandchild (both while the leader is live and after the leader exits as a zombie prior to reaping), `disable_core_dumps` (`RLIMIT_CORE=0`), `wait_timeout` expiry vs early exit, and `WaitUsage` reporting.
  - Run `quest test --tier pr` and `quest test --tier gate` (building 1-stage `build/rattle-dev` and proving `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules).

## Closes

- [#237](https://github.com/kixel-ai/rattle/issues/237)

## Required

- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - PR `#36` introduces `Children.antt` and `rattle/library/std/src/process/`

## Related

- [#251](https://github.com/kixel-ai/rattle/issues/251) - folded into this quest (closed as duplicate of `#237`; contributes parameterized `kill_group(Signal)` and unit-normalized `max_rss_bytes`)
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` `hosted.c` runtime ABI coordination
- [Expose modeled Linux prctl helpers and std::os::linux::thread::current_cpu](/quest/m4/linux-prctl-auxv-perf-and-current-cpu.md) - sibling `m4` quest whose PGID teardown need is satisfied here

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev`, proves `logic/linux` + `//library/std` + `//compiler:proved` + `//compiler:verdicts`, and runs process-supervision tests
