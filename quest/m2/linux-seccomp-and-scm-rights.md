# [M] Expose already-modeled Linux seccomp and AF_UNIX SCM_RIGHTS fd passing

## Goal

Expose proven, additive `std::os::linux` wrappers for two security and IPC primitives already modeled in `x86-model/x86-user`—`seccomp` BPF syscall filtering (for self-sandboxing relays and untrusted media decoders in `moq`, `kodecs`, and `klaw`) and `AF_UNIX` `SCM_RIGHTS` file-descriptor passing with `MSG_CMSG_CLOEXEC` and full descriptor-table accounting (for multi-process privilege separation and zero-downtime socket handoff)—with zero new axioms.

Non-goals: duplicating general `sendmsg`/`recvmsg` cmsg control-buffer framing owned by [`/quest/m1/linux-cmsg-and-batched-udp.md`](/quest/m1/linux-cmsg-and-batched-udp.md) (`PR #25`), adding `SECCOMP_RET_USER_NOTIF` supervisor loops, or spawning child processes (owned by [`/quest/m4/std-process-command.md`](/quest/m4/std-process-command.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ expose `seccomp` and `AF_UNIX` `SCM_RIGHTS` in `m2` using their existing `x86-user` models, preserving Rattle's descriptor-table and abort soundness invariants.

- **Sound `seccomp` admission ([`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:840-849`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L840-L849), [`x86-model/x86-user/antt/X86User/Linux/Seccomp.antt`](/x86-model/x86-user/antt/X86User/Linux/Seccomp.antt), [`rattle/logic/linux/calls/src/Calls.antt:585`](/rattle/logic/linux/calls/src/Calls.antt#L585)):**
  - `Calls.antt:585` currently excludes `seccomp` because *"A filter could refuse a call that the program needs"* (killing the process with `SIGSYS` or failing runtime calls like `mmap`/`futex`/`exit_group`).
  - Design and prove a sound admission boundary in `rattle/logic/linux/` and `rattle/compiler/backend/refinement/linux/`: keep `seccomp` strictly `#[partial] #[unconfined]` and model `SECCOMP_SET_MODE_FILTER` (without `SECCOMP_FILTER_FLAG_NEW_LISTENER`) as permitting subsequent process termination/abort if a filter kills or rejects a runtime syscall, updating [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) and verdict notes cleanly without weakening non-`seccomp` programs.
  - Expose safe typed wrappers (`seccomp_set_mode_filter`, `seccomp_get_action_avail`, `prctl(PR_SET_NO_NEW_PRIVS)`) in `rattle/library/std/src/os/linux/`.
- **`AF_UNIX` `SCM_RIGHTS` with `MSG_CMSG_CLOEXEC` & descriptor accounting ([`Rows.antt:635-649`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L635-L649), [`rattle/logic/linux/descriptors/src/Table.antt`](/rattle/logic/linux/descriptors/src/Table.antt)):**
  - Build on `PR #25`'s cmsg `Message` control-buffer foundation to support `SCM_RIGHTS` send and receive on `AF_UNIX` sockets.
  - Enforce `MSG_CMSG_CLOEXEC` on `recvmsg` whenever `SCM_RIGHTS` control space is provided, and extend `rattle/logic/linux/descriptors/src/Table.antt` + `rattle/compiler/backend/refinement/linux/` to explicitly account for every received file descriptor (updating `AreFiles` / owned-descriptor sets so received descriptors cannot silently alias or violate closed-fd invariants).
  - Expose safe `send_fds` / `recv_fds` wrappers in `rattle/library/std/src/os/linux/net.rt` returning owned `OwnedFd` / `File` handles (never leaking raw integers unchecked), and coordinate ABI parity with `mir2llvm`'s `hosted.c` ([`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native `x86_64-linux` integration tests installing a `SECCOMP_RET_ERRNO` filter (verifying blocked syscall returns expected `errno` while allowed syscalls continue) and passing a pipe/socket fd across an `AF_UNIX` `socketpair` with `MSG_CMSG_CLOEXEC` verified via `F_GETFD`.

## Related

- [Add proven Linux cmsg control-data and batched UDP (sendmmsg/recvmmsg) support](/quest/m1/linux-cmsg-and-batched-udp.md) - prerequisite `m1` `cmsg` control-buffer foundation (`PR #25`)
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` `hosted.c` support for `SCM_RIGHTS`
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - complementary `m4` privilege-separation/process-spawning quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + backend refinement + `std`, and running native Linux `seccomp`/`SCM_RIGHTS` tests require x86-64 Linux
