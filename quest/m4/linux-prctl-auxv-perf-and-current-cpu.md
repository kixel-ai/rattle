# [M] Expose modeled Linux prctl helpers and std::os::linux::thread::current_cpu

## Goal

Admit the five Linux `prctl` rows (`PR_GET_AUXV` for `AT_HWCAP`/`AT_HWCAP2`/`AT_SECURE`, `PR_TASK_PERF_EVENTS_ENABLE`, `PR_TASK_PERF_EVENTS_DISABLE`, `PR_CAP_AMBIENT_CLEAR_ALL`, and `PR_SET_SECUREBITS`) in `rattle/logic/linux/` and backend refinement (`Passing.antt`, plus the targeted `x86-model` Lean+AnTT `getAuxv` reply-alignment update needed so `PR_GET_AUXV`'s trace matches user memory), and expose clean typed wrappers under `std::os::linux` alongside a typed `std::os::linux::thread::current_cpu()` wrapper over existing `getcpu` ([`rattle/library/std/src/os/linux.rt:2714-2729`](/rattle/library/std/src/os/linux.rt#L2714-L2729)) with zero new axioms.

Non-goals (explicitly rejected from `std::os::linux` and kept in `swole`'s audited `[foreign]` host layer): admitting `perf_event_open` + `PERF_EVENT_IOC_*` (unmodeled in `x86-model` [`Sysno.antt`](/x86-model/x86-user/antt/X86User/Abi/Sysno.antt) and relies on kernel-mutated `MAP_SHARED` rings + async overflow signals), admitting `MAP_SHARED` `mmap`/`munmap` (directly violates MIR's disjoint-memory model at [`Calls.antt:564-569`](/rattle/logic/linux/calls/src/Calls.antt#L564-L569) and `SIGBUS` assumptions in [`DETAILS.md:58`](/rattle/compiler/backend/refinement/DETAILS.md#L58)), admitting in-process `unshare`/`mount`/`mount_setattr`/`ioctl(SIOCSIFFLAGS)` (excluded at [`Calls.antt:615-619`](/rattle/logic/linux/calls/src/Calls.antt#L615-L619) and [`DETAILS.md:58-64`](/rattle/compiler/backend/refinement/DETAILS.md#L58-L64), breaking executable stability, `Table.antt`, and thread sharing in [`Syscalls.antt:204`](/x86-model/x86-user/antt/X86User/Linux/Syscalls.antt#L204) / [`Fork.antt:338,467`](/x86-model/x86-user/antt/X86User/Linux/Fork.antt#L338)), or duplicating `getcpu` (already on `main`), `sched_setaffinity` (already in PR `#37`), or child PGID teardown (owned by [`/quest/m4/std-process-command-extensions.md`](/quest/m4/std-process-command-extensions.md)).

## Plan

Decided 2027-01-01 (maintainer, `/quest-import` `#242`): ✅ narrow `#242` to an `[M]` `m4` quest admitting the five `prctl` rows (`PR_GET_AUXV`, `PR_TASK_PERF_EVENTS_{ENABLE,DISABLE}`, `PR_CAP_AMBIENT_CLEAR_ALL`, `PR_SET_SECUREBITS`)—updating `Passing.antt` for all five and aligning `x86-model`'s `getAuxv` reply outputs for `PR_GET_AUXV`—plus a typed `std::os::linux::thread::current_cpu()` wrapper over existing `getcpu`, sequenced after PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) so `current_cpu()` lands alongside PR `#37`'s `os/linux/thread.rt` without regenerating `linux.rt` twice; **reject** `perf_event_open`, `MAP_SHARED` `mmap`, and in-process `unshare`/`mount`/`SIOCSIFFLAGS` from `std::os::linux` (those stay in `swole`'s narrow audited `[foreign]` host layer) (alternatives: admitting the full raw syscall bag into `library/std` rejected as breaking `Calls.antt:564-569,615-619`, `DETAILS.md:58-64`, and `VISION.md`'s soundness anti-goals; closing `#242` outright rejected because the five `prctl`s are sound under `DETAILS.md` and useful for native Rattle ISA detection and capability tightening without FFI).

- **1. Inventory of `#242` items (settled scope vs already-covered vs rejected):**
  - **Already on `main`:** `getcpu` is already vetted and exposed at [`rattle/logic/linux/calls/src/Calls.antt:188`](/rattle/logic/linux/calls/src/Calls.antt#L188) and [`rattle/library/std/src/os/linux.rt:2714-2729`](/rattle/library/std/src/os/linux.rt#L2714-L2729); only the typed wrapper `std::os::linux::thread::current_cpu()` is missing.
  - **Already in PR `#37`:** `sched_setaffinity` and `std::os::linux::thread::set_affinity(&[usize])` are delivered by [`/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md).
  - **Covered by `#237`/`#251`:** child process-group isolation (`setpgid`) and group teardown (`kill_group`) are delivered by [`/quest/m4/std-process-command-extensions.md`](/quest/m4/std-process-command-extensions.md).
  - **Rejected from `std::os::linux` (stays in `swole`'s `[foreign]` host layer):** `perf_event_open` + `PERF_EVENT_IOC_*`, `MAP_SHARED` `mmap`/`munmap`, `unshare`, `mount`, `mount_setattr`, `ioctl(SIOCSIFFLAGS)`, and raw `waitid(WNOWAIT)`.
  - **In scope (`x86-model` status):**
    - Four plain `else world` options (**zero `x86-model` edits**):
      - [`Rows.antt:903`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L903): `PR_SET_SECUREBITS` (`28`)
      - [`Rows.antt:907-908`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L907-L908): `PR_TASK_PERF_EVENTS_DISABLE` (`31`), `PR_TASK_PERF_EVENTS_ENABLE` (`32`)
      - [`Rows.antt:916`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L916): `PR_CAP_AMBIENT` (`47`, restricted in `may_pass` to `PR_CAP_AMBIENT_CLEAR_ALL` = `4` with trailing args `0`, matching already-vetted `capset` at [`Calls.antt:227`](/rattle/logic/linux/calls/src/Calls.antt#L227))
    - One auxv query option (**requires targeted `x86-model` Lean+AnTT reply alignment**):
      - [`Rows.antt:925`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L925) & [`Prctl.antt:71-79`](/x86-model/x86-user/antt/X86User/Linux/Prctl.antt#L71-L79): `PR_GET_AUXV` (`0x41555856`, `outPartialSized 2`). Today `unmarshal` ([`Marshal.antt:579-584`](/x86-model/x86-user/antt/X86User/Linux/External/Marshal.antt#L579-L584)) writes arbitrary world `outputs` into the user buffer and `getAuxv` then overwrites that same buffer with `savedAuxv` (documented at [`CLAIM.md:89`](/x86-model/x86-user/docs/CLAIM.md#L89): *"`PR_GET_AUXV` may show any bytes up to its result"*, the same mismatch that excludes `RLIMIT_STACK` at [`SystemCalls.antt:57-59`](/rattle/logic/linux/calls/src/SystemCalls.antt#L57-L59)). Without aligning `getAuxv` so the trace's shown output bytes equal the `savedAuxv` bytes copied to memory, `IsCompiledFrom` cannot prove the MIR buffer matches memory.

- **2. Align `PR_GET_AUXV` in `x86-model`, admit the 5 `prctl` entries in `rattle/logic/linux/`, and update backend refinement (`Passing.antt`):**
  - **Align `getAuxv` in `x86-model` (Lean + AnTT parity):** Update `getAuxv` in [`x86-model/x86-user/lean/X86User/Linux/Prctl.lean`](/x86-model/x86-user/lean/X86User/Linux/Prctl.lean#L32) and [`x86-model/x86-user/antt/X86User/Linux/Prctl.antt:71-79`](/x86-model/x86-user/antt/X86User/Linux/Prctl.antt#L71-L79) (plus `External/Marshal.*` as needed and [`x86-model/x86-user/docs/CLAIM.md:89`](/x86-model/x86-user/docs/CLAIM.md#L89)) so the syscall trace reply's output bytes for `PR_GET_AUXV` equal the `savedAuxv` slice written to user memory (rather than overwriting arbitrary world bytes after `unmarshal`), keeping Lean and AnTT models in lockstep.
  - **Admit in `rattle/logic/linux/`:** Add `prctl_get_auxv`, `prctl_task_perf_events_enable`, `prctl_task_perf_events_disable`, `prctl_cap_ambient_clear_all`, and `prctl_set_securebits` to [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt), and update `may_pass Sysno.prctl` in [`rattle/logic/linux/calls/src/SystemCalls.antt:130`](/rattle/logic/linux/calls/src/SystemCalls.antt#L130) and the matching tests in [`rattle/logic/linux/signatures/src/Signatures.antt:49-50,145-150`](/rattle/logic/linux/signatures/src/Signatures.antt#L49-L150) so:
    - `PR_CAP_AMBIENT` accepts **only** `PR_CAP_AMBIENT_CLEAR_ALL` (`arg1 == 4`) with `arg2 == 0 && arg3 == 0 && arg4 == 0` (preventing raising ambient capabilities).
    - `PR_GET_AUXV` enforces its `outPartialSized 2` buffer-length parameter contract cleanly in `Row.antt` and [`rattle/library/std/generate-linux.sh`](/rattle/library/std/generate-linux.sh) (verifying byte vs item sizing).
  - **Also admit `prctl_set_thp_disable`** (`PR_SET_THP_DISABLE` = `41`, folded in from [`#272`](https://github.com/kixel-ai/rattle/issues/272) 2027-01-02): a sixth row, plain like the first four, already modeled at [`Rows.antt:914`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L914), so it needs no `x86-model` edit. Add `41` to `plain_option`, have `may_pass` require 0 or 1 and then three zeros, and wrap it as `std::os::linux::set_thp_disabled(bool)`. AnTT turns huge pages off at startup to keep its memory use down ([`antt-process-sys`](/antt/crates/antt-process-sys/src/lib.rs#L74-L83)). Children inherit the setting, so document that.
  - **Update backend refinement proofs (`Passing.antt`):** Extend `guard_of Sysno.prctl` ([`rattle/compiler/backend/refinement/linux/lemmas/Follows/Transfers/Passing.antt:101`](/rattle/compiler/backend/refinement/linux/lemmas/Follows/Transfers/Passing.antt#L101)) and `plain_option` ([`Passing.antt:366-380`](/rattle/compiler/backend/refinement/linux/lemmas/Follows/Transfers/Passing.antt#L366-L380)) to include `[ 28, 31, 32, 47 ]`, and add the `PR_GET_AUXV` (`0x41555856`) branch in `Passing.antt` proving refinement against the aligned `getAuxv` model so `one_suffices` in `Transfers/Rows.antt` discharges all five rows.
  - Regenerate `SysCalls.antt`, `runtime/src/calls.rt`, `linux.rt`, and `Wrappers.antt` via [`rattle/logic/linux/generate.sh`](/rattle/logic/linux/generate.sh) and [`rattle/library/std/generate-linux.sh`](/rattle/library/std/generate-linux.sh).

- **3. Expose typed wrappers in `rattle/library/std/src/os/linux/`:**
  - Add `std::os::linux::thread::current_cpu() -> io::Result<(u32, u32)>` (or `CurrentCpu { cpu: u32, node: u32 }` / `current_cpu() -> io::Result<u32>`) over existing `std::os::linux::getcpu` inside PR `#37`'s `rattle/library/std/src/os/linux/thread.rt`.
  - Add a bounded `auxv` reader over `prctl_get_auxv` exposing typed queries for `AT_HWCAP`, `AT_HWCAP2`, and `AT_SECURE` (returning `io::Result<Option<u64>>`, propagating `EINVAL` cleanly on Linux `< 6.4` kernels where `PR_GET_AUXV` is unsupported rather than panicking, and handling truncated buffers cleanly).
  - Add typed wrappers for `enable_task_perf_events()`, `disable_task_perf_events()`, `clear_ambient_capabilities()`, and `set_securebits(u32)` with exact `Allows.antt` entries ([`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt)), and document the capability/sandboxing boundary in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).

- **4. Tests & verification:**
  - Add proved unit tests for `auxv` `(u64, u64)` pair parsing (including `AT_NULL` termination, odd trailing bytes, and absent keys) and `EveryTest.antt` checks rejecting non-`PR_CAP_AMBIENT_CLEAR_ALL` arguments.
  - Add native Linux integration tests exercising `current_cpu()`, `PR_GET_AUXV` (`AT_HWCAP`/`AT_SECURE`, accepting `EINVAL` cleanly on kernels `< 6.4`), `disable_task_perf_events()` / `enable_task_perf_events()`, and `clear_ambient_capabilities()`.
  - Run `quest test --tier pr` and `quest test --tier gate` (building 1-stage `build/rattle-dev` and proving `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules).

## Closes

- [#242](https://github.com/kixel-ai/rattle/issues/242)

## Required

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - PR `#37` creates `rattle/library/std/src/os/linux/thread.rt` (for `sched_setaffinity`) and regenerates `Calls.antt`, `linux.rt`, `Wrappers.antt`, and `SysCalls.antt`

## Related

- [Add a process liveness check and Darwin memory figures to std](/quest/m4/process-liveness-and-darwin-memory.md) - owns the rest of `#272`
- [Extend std::process::Command with current_dir, portable handles, process-group teardown, RLIMIT_CORE=0, wait_timeout, and rusage](/quest/m4/std-process-command-extensions.md) - delivers the process-group supervision (`setpgid`/`kill_group`) portion of `#242`

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev`, proves `logic/linux` + `//library/std` + `//compiler:proved` + `//compiler:verdicts`, and runs native Linux `prctl`/`getcpu` tests
