# [M] Expose typed Linux seccomp filter builder

## Goal

Expose a proven, additive, sound restricted typed `seccomp` filter builder in `std::os::linux` built on the existing `x86-model/x86-user` `seccomp` model—enabling self-sandboxing relays and untrusted media decoders in `moq`, `kodecs`, and `klaw` without allowing filters to forge `SECCOMP_RET_ERRNO | 0` success or break required runtime syscalls—with zero new axioms.

Non-goals: exposing raw arbitrary BPF `seccomp` bytecode (which could return `SECCOMP_RET_ERRNO | 0` and violate output-buffer contracts or deny runtime syscalls), `AF_UNIX` `SCM_RIGHTS` file-descriptor passing (split into parallel quest [`/quest/m2/linux-scm-rights.md`](/quest/m2/linux-scm-rights.md)), adding `SECCOMP_RET_USER_NOTIF` supervisor loops, or spawning child processes (owned by [`/quest/m4/std-process-command.md`](/quest/m4/std-process-command.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ keep this quest focused on the sound typed `seccomp` filter builder and its `Executable.antt` refinement proof while splitting unrelated `AF_UNIX` `SCM_RIGHTS` fd passing into parallel [`/quest/m2/linux-scm-rights.md`](/quest/m2/linux-scm-rights.md).

- **Sound typed `seccomp` filter builder ([`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:840-849`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L840-L849), [`x86-model/x86-user/antt/X86User/Linux/Seccomp.antt`](/x86-model/x86-user/antt/X86User/Linux/Seccomp.antt), [`rattle/logic/linux/calls/src/Calls.antt:585`](/rattle/logic/linux/calls/src/Calls.antt#L585), [`rattle/compiler/backend/refinement/linux/specs/Executable.antt:166`](/rattle/compiler/backend/refinement/linux/specs/Executable.antt#L166)):**
  - `Executable.antt:166` currently assumes `launch.seccomp (Sysno.number call) args ≡ none`, because an arbitrary filter can (a) return `SECCOMP_RET_ERRNO | 0` to skip a syscall while returning `0` so proved code reads uninitialized output buffers, or (b) refuse a runtime syscall (`mmap`, `munmap`, `mprotect`, `mremap`, `brk`, `futex`, `clone3`, `exit`, `exit_group`, `rt_sig*`) without aborting.
  - Design and prove a sound admission boundary in `rattle/logic/linux/` and `rattle/compiler/backend/refinement/linux/`: keep raw `seccomp(SECCOMP_SET_MODE_FILTER, ...)` private and expose a **restricted, typed filter builder** in `rattle/library/std/src/os/linux/` (strictly `#[partial] #[unconfined]`) whose generated BPF program is proven to:
    1. Unconditionally allow (`SECCOMP_RET_ALLOW`) every syscall required by Rattle's runtime (matching the exact set forced by `NeedsCall`).
    2. Restrict user-configured rules to `SECCOMP_RET_ALLOW`, `SECCOMP_RET_ERRNO` with `1 <= errno <= 4095` (strictly forbidding `errno == 0` so no syscall can fake success without filling output buffers), or `SECCOMP_RET_KILL_PROCESS` (modeled cleanly as process abort).
  - Relax `Executable.antt:166` only for programs matching that proven filter invariant (preserving all existing syscall output contracts) and document the exact `seccomp` claim in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md). Expose `seccomp_get_action_avail` and `prctl(PR_SET_NO_NEW_PRIVS)` alongside the builder.
- **Found 2026-12-29, before any installer lands:** `Executable.antt:166` can't be relaxed for a filter that refuses a call the program makes, however its actions are restricted, unless what the theorem claims changes too. [`Filters.antt`](/rattle/compiler/backend/refinement/linux/tests/lemmas/Filters.antt) has the machine-checked counterexamples.
  - `refuseSyscall` turns a call down before the model makes a request, so the trace has no event, while MIR's has a request and a reply. An honest `EPERM` breaks `RunsAs`.
  - `SECCOMP_RET_KILL_PROCESS` shows as `crashed`, which MIR never allows. It isn't a clean abort in the current claim.
  - `NeedsCall` also covers each call that the program's MIR can reach, and not only the runtime's. So a filter that allows all of it never refuses anything the program does, and the native `EPERM` test can't pass under the present claim.
  - The errno range must be 1 to 511, not 4095. The model leaves 515 and up undefined, and 512 to 514 can make Linux repeat the call.
  - The refinement proof fixes one filter at launch (`Setup.filter`), so it also needs a filter that changes as the program runs, and a call shape for the `sock_fprog` header and its instructions.
  - Commit `0be9454b3` has the unproved wrappers, builder and call rows. Its installer is public, and its row has a null filter, so don't reuse either as it is.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add negative tests confirming the typed builder rejects `errno == 0` and cannot block required runtime syscalls, plus native `x86_64-linux` integration tests installing a `SECCOMP_RET_ERRNO(EPERM)` filter and verifying blocked syscalls return `EPERM` while allowed runtime syscalls keep working.

## Related

- [Expose proven AF_UNIX SCM_RIGHTS fd passing with MSG_CMSG_CLOEXEC](/quest/m2/linux-scm-rights.md) - sibling `m2` IPC quest split for parallel execution
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted Linux sandboxing/IPC tracking
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - complementary `m4` privilege-separation/process-spawning quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + backend refinement + `std`, and running native Linux `seccomp` tests require x86-64 Linux
