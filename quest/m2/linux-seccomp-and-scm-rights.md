# [M] Expose typed Linux seccomp filter builder and AF_UNIX SCM_RIGHTS fd passing

## Goal

Expose proven, additive `std::os::linux` wrappers for two security and IPC primitives already modeled in `x86-model/x86-user`—a sound, restricted typed `seccomp` filter builder (for self-sandboxing relays and untrusted media decoders in `moq`, `kodecs`, and `klaw` without allowing filters to forge `SECCOMP_RET_ERRNO | 0` success or break runtime syscalls) and `AF_UNIX` `SCM_RIGHTS` file-descriptor passing with `MSG_CMSG_CLOEXEC` and full descriptor-table accounting (for multi-process privilege separation and zero-downtime socket handoff)—with zero new axioms.

Non-goals: exposing raw arbitrary BPF `seccomp` bytecode (which could return `SECCOMP_RET_ERRNO | 0` and violate output-buffer contracts or deny runtime syscalls), duplicating general `sendmsg`/`recvmsg` cmsg control-buffer framing owned by [`/quest/m1/linux-cmsg-and-batched-udp.md`](/quest/m1/linux-cmsg-and-batched-udp.md) (`PR #25`), adding `SECCOMP_RET_USER_NOTIF` supervisor loops, or spawning child processes (owned by [`/quest/m4/std-process-command.md`](/quest/m4/std-process-command.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ expose `seccomp` and `AF_UNIX` `SCM_RIGHTS` in `m2` using their existing `x86-user` models, preserving Rattle's output-buffer, runtime-syscall, and descriptor-table soundness invariants.

- **Sound typed `seccomp` filter builder ([`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:840-849`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L840-L849), [`x86-model/x86-user/antt/X86User/Linux/Seccomp.antt`](/x86-model/x86-user/antt/X86User/Linux/Seccomp.antt), [`rattle/logic/linux/calls/src/Calls.antt:585`](/rattle/logic/linux/calls/src/Calls.antt#L585), [`rattle/compiler/backend/refinement/linux/specs/Executable.antt:166`](/rattle/compiler/backend/refinement/linux/specs/Executable.antt#L166)):**
  - `Executable.antt:166` currently assumes `launch.seccomp (Sysno.number call) args ≡ none`, because an arbitrary filter can (a) return `SECCOMP_RET_ERRNO | 0` to skip a syscall while returning `0` so proved code reads uninitialized output buffers, or (b) refuse a runtime syscall (`mmap`, `munmap`, `mprotect`, `mremap`, `brk`, `futex`, `clone3`, `exit`, `exit_group`, `rt_sig*`) without aborting.
  - Design and prove a sound admission boundary in `rattle/logic/linux/` and `rattle/compiler/backend/refinement/linux/`: keep raw `seccomp(SECCOMP_SET_MODE_FILTER, ...)` private and expose a **restricted, typed filter builder** in `rattle/library/std/src/os/linux/` (strictly `#[partial] #[unconfined]`) whose generated BPF program is proven to:
    1. Unconditionally allow (`SECCOMP_RET_ALLOW`) every syscall required by Rattle's runtime (`mmap`, `munmap`, `mprotect`, `mremap`, `brk`, `futex`, `clone3`, `exit`, `exit_group`, signal/stack runtime calls).
    2. Restrict user-configured rules to `SECCOMP_RET_ALLOW`, `SECCOMP_RET_ERRNO` with `1 <= errno <= 4095` (strictly forbidding `errno == 0` so no syscall can fake success without filling output buffers), or `SECCOMP_RET_KILL_PROCESS` (modeled cleanly as process abort).
  - Relax `Executable.antt:166` only for programs matching that proven filter invariant (preserving all existing syscall output contracts) and document the exact `seccomp` claim in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md). Expose `seccomp_get_action_avail` and `prctl(PR_SET_NO_NEW_PRIVS)` alongside the builder.
- **`AF_UNIX` `SCM_RIGHTS` with `MSG_CMSG_CLOEXEC` & descriptor accounting ([`Rows.antt:635-649`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L635-L649), [`rattle/logic/linux/descriptors/src/Table.antt`](/rattle/logic/linux/descriptors/src/Table.antt)):**
  - Build on [`/quest/m1/linux-cmsg-and-batched-udp.md`](/quest/m1/linux-cmsg-and-batched-udp.md)'s cmsg `Message` control-buffer foundation to support `SCM_RIGHTS` send and receive on `AF_UNIX` sockets.
  - Enforce `MSG_CMSG_CLOEXEC` on `recvmsg` whenever `SCM_RIGHTS` control space is provided, and extend `rattle/logic/linux/descriptors/src/Table.antt` + `rattle/compiler/backend/refinement/linux/` to explicitly account for every received file descriptor (updating `AreFiles` / owned-descriptor sets so received descriptors cannot silently alias or violate closed-fd invariants).
  - Expose safe `send_fds` / `recv_fds` wrappers in `rattle/library/std/src/os/linux/net.rt` returning owned `OwnedFd` / `File` handles (never leaking raw integers unchecked), and coordinate ABI parity with `mir2llvm`'s `hosted.c` ([`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add negative tests confirming the typed builder rejects `errno == 0` and cannot block required runtime syscalls, plus native `x86_64-linux` integration tests installing a `SECCOMP_RET_ERRNO(EPERM)` filter and passing a pipe/socket fd across an `AF_UNIX` `socketpair` with `MSG_CMSG_CLOEXEC` verified via `F_GETFD`.

## Required

- [Add proven Linux cmsg control-data support for sendmsg/recvmsg](/quest/m1/linux-cmsg-and-batched-udp.md) - `SCM_RIGHTS` requires the `Messages.antt` non-empty control-buffer foundation (`PR #25`)

## Related

- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` `hosted.c` support for `SCM_RIGHTS`
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - complementary `m4` privilege-separation/process-spawning quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + backend refinement + `std`, and running native Linux `seccomp`/`SCM_RIGHTS` tests require x86-64 Linux
