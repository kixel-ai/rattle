# [M] Add narrow modeled external-child std::process::Command

## Goal

Design, model, and expose a narrow, zero-axiom `std::process::Command` API in `library/std` for spawning external child programs (executable path, argv, envp, inherited/piped/null stdin/stdout/stderr, `wait`/`try_wait`, `kill`, and `ExitStatus`) where the spawned child lives strictly in the external `World` and never shares Rattle's address space—unblocking native Rattle CLIs, build tools, and supervisor wrappers (`snek`, `klaw`, `kodecs` FFmpeg/test harnesses) while preserving Rattle's single-process memory model.

Non-goals: exposing general `fork()`, `clone()`, or arbitrary pre-`exec` user callbacks in a forked address space (which would violate Rattle's single-process memory theorem), exposing `execve` replacing the current Rattle process image, or adding unproved `unsafe` libc shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ plan narrow modeled external-child spawning in `m4` (independent of `m3`) with zero axioms and no general `fork()`, reconciling [`anthropics/rattle#1768`](https://github.com/anthropics/rattle/issues/1768) under Rattle's single-process memory model.

- **Architecture & verification-boundary gate (`rattle/logic/semantics/`, `rattle/logic/linux/`, `rattle/compiler/backend/refinement/linux/`):**
  - First decide between two zero-axiom implementation boundaries:
    1. **Native `x86-user` atomic spawn helper:** Expose a single atomic `spawn` runtime primitive over `x86-model/x86-user`'s existing [`X86User/Linux/Fork.antt`](/x86-model/x86-user/antt/X86User/Linux/Fork.antt), [`Execve/`](/x86-model/x86-user/antt/X86User/Linux/Execve/), [`Wait.antt`](/x86-model/x86-user/antt/X86User/Linux/Wait.antt), [`Children.antt`](/x86-model/x86-user/antt/X86User/Linux/Children.antt), and [`Rows.antt`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L775-L796) (`waitid`, `pidfd_open`, `pidfd_send_signal`, `PR_SET_PDEATHSIG`), where the compiler's own verified runtime stub runs `vfork` + `dup2`/`close` + `execve` without ever running user Rattle code in the child, so user MIR sees only an atomic external-world `spawn` call returning a `pidfd` descriptor tracked in [`rattle/logic/linux/descriptors/src/Table.antt`](/rattle/logic/linux/descriptors/src/Table.antt).
    2. **MIR-level hosted syscall + `mir2llvm` `hosted.c` fallback:** If proving `IsCompiledFrom` across the `vfork`+`execve` runtime stub proves disproportionate under our LLVM-first short-term strategy, model `spawn`/`wait_child`/`kill_child` cleanly as MIR-level external-world syscalls (with `Table.antt` `pidfd`/pipe descriptor accounting), execute them via `mir2llvm/src/hosted.c` ([`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)), and defer `Refusal::Unsupported` until executable linking when a reached function invokes `Command` (using the reachability-gated refusal mechanism from [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md) so `object --baseline` on `library/std` never breaks).
  - Record which path was taken and update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md:521`](/rattle/docs/REFERENCE.md#L521) (which currently states the standard library "can't start a process"), and [`rattle/library/std/README.md`](/rattle/library/std/README.md) with the exact claim boundary.
- **Non-self-signaling guarantee for `Child::kill` ([`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt), [`rattle/compiler/backend/refinement/DETAILS.md`](/rattle/compiler/backend/refinement/DETAILS.md)):**
  - Because `std::os::linux::pidfd_open` is already public for any PID, admitting a public `pidfd_send_signal` wrapper would let safe code call `pidfd_open(getpid(), 0)` and signal its own process—breaking the refinement theorem's no-self-signal assumption (`DETAILS.md`).
  - Never expose a general public `pidfd_send_signal` wrapper: ensure `Child::kill` can signal **only a `pidfd` returned by `spawn`**—either via a `pub(crate)` `if_private` entry in [`rattle/library/std/generate-linux.sh:307`](/rattle/library/std/generate-linux.sh#L307) wrapped exclusively by `Child` (never constructible from arbitrary `pidfd_open`) or via a dedicated built-in `kill_child` operation restricted to spawned child handles—and document this invariant in `Calls.antt`.
- **Additive `std::process` API (`rattle/library/std/src/process/`):**
  - Implement `Command`, `Stdio` (`Inherit`, `Piped`, `Null`), `Child`, `ChildStdin`, `ChildStdout`, `ChildStderr`, `Output`, and `ExitStatus` as `#[partial] #[unconfined]` APIs with full descriptor-ownership and non-aliasing contracts (`Drop` on `Child` closes its `pidfd` without leaking descriptors, and pipe ends are closed cleanly in both parent and child via `O_CLOEXEC`).
  - Reject NUL bytes in program/arg/env strings cleanly with `io::Error` (no panic on untrusted arguments).
- **Verification & bootstrap:**
  - Add integration tests exercising `Command::new(...).arg(...).env(...).stdout(Stdio::piped()).output()`, non-zero exit codes, `kill()` + `wait()`, invalid/missing executable errors, and clean pipe EOF / fd-leak checks.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` `hosted.c` runtime support for `Command`
- [Expose already-modeled Linux seccomp and AF_UNIX SCM_RIGHTS fd passing](/quest/m2/linux-seccomp-and-scm-rights.md) - complementary `m2` multi-process IPC and sandboxing quest
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - sibling `m4` stdlib quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running Linux child-process tests require x86-64 Linux
