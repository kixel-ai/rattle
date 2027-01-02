# [M] Add a process liveness check and Darwin memory figures to std

## Goal

A native-Rattle AnTT can do on Linux and macOS what [`antt-process-sys`](/antt/crates/antt-process-sys/src/lib.rs) does in Rust: ask whether a process still exists, and on macOS read its own memory footprint and the machine's total and available memory. Each answer is typed, and a failure is an error, never a made-up number.

Non-goals: sending any signal, `kill` with a signal argument, watching a process until it exits, `/proc` emulated on macOS, or a portable memory API, since Linux programs read `/proc` and cgroups through `std::fs`.

## Plan

Decided 2027-01-02 (triage, `/quest-import` `#272`): ✅ build the Linux check on `pidfd_open`, which `std` already exposes, and model narrow Darwin calls for the rest. `PR_SET_THP_DISABLE` moves to [the `prctl` quest](/quest/m4/linux-prctl-auxv-perf-and-current-cpu.md) as a row that the x86 model already has (rejected: admitting `kill` on Linux even with signal 0, since [`Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt#L584-L586) leaves out every call that can signal the process; `/proc` strings made up by snek's runtime; one quest per call).

- **1. `std::process::exists(pid: u32) -> io::Result<bool>`:**
  - Linux: `pidfd_open(pid, 0)`. `ESRCH` means no, and a descriptor means yes and is closed. Every other error is returned, and never read as "gone", since [the caller](/antt/crates/antt-cli/src/sweep.rs#L61) deletes files of processes that are gone.
  - macOS: a hosted call that takes only a process ID. Its contract is that no signal is sent, so the runtime fixes the signal to 0. `EPERM` means yes.
  - Refuse 0 and anything above `i32::MAX` before the call, as those name groups. Document that an ID may be reused, so "yes" may be about another process, and that a zombie exists.
- **2. `std::os::darwin::memory`:** `footprint()` (`proc_pid_rusage`, `ri_phys_footprint`), `total()` (`hw.memsize`) and `available()` (`host_statistics64`), each `io::Result<u64>` in bytes. Keep the formula for available memory that [`antt-process-sys`](/antt/crates/antt-process-sys/src/lib.rs#L106) uses. The hosted calls return these numbers and no Darwin structs, so struct layouts stay in the runtime.
- **Logic:** add the Darwin calls to the `rattle/logic/darwin/` tables from the required quest. Their answers are the host's and unconstrained, so no proof can rest on them. Native x86-64 links refuse them, as for other hosted calls.
- **Downstream:** tell [snek's quest](https://github.com/kixel-ai/snek/blob/main/quest/m21/hosted-process-watcher-and-darwin-memory.md) the final names, and that Linux needs `pidfd_open` and not a `kill` call.
- **Tests:** the program's own ID exists; an exited and reaped child's doesn't; 0 and `u32::MAX` are refused; an `EPERM` or `EINVAL` from the host isn't "gone". On macOS, touching 64 MiB raises the footprint by about that, and it stays below the total.
- **Verification:** `quest test --tier pr`, with no new axiom or `unproved` module.

## Closes

- [#272](https://github.com/kixel-ai/rattle/issues/272)

## Required

- [Parameterize std::env host identity, startup, current_exe, env paths, and portable Ctrl-C by BuildTarget](/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md) - creates `rattle/logic/darwin/` and macOS programs that run

## Related

- [Build native-Rattle antt-base: safe doubling-slab arena, bytes/SHA-256, BigNat, JSON, and memory meter](/quest/m4/zero-rust/native-antt-base-arena-and-meter.md) - its memory meter uses the Darwin figures
- [Extend std::process::Command with current_dir, portable handles, process-group teardown, RLIMIT_CORE=0, wait_timeout, and rusage](/quest/m4/std-process-command-extensions.md) - signals and waits for a program's own children

## Hosts

- linux
- x86_64 - proves `logic` and `//library/std`
- macos - runs the Darwin calls
