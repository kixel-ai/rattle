# [M] Expose proven AF_UNIX SCM_RIGHTS fd passing with MSG_CMSG_CLOEXEC

## Goal

Expose proven, additive `std::os::linux` wrappers for `AF_UNIX` `SCM_RIGHTS` file-descriptor passing (`send_fds` and `recv_fds`) enforcing `MSG_CMSG_CLOEXEC` with full `AreFiles` / owned-descriptor-table accounting on top of [PR #25](https://github.com/kixel-ai/rattle/pull/25)'s already-merged `send_message_with` / `receive_message_with` and `Table.antt` `SCM_RIGHTS` accounting, enabling multi-process privilege separation and zero-downtime socket handoff across `moq`, `kodecs`, and `klaw` with zero new axioms.

Non-goals: exposing a typed `seccomp` filter builder or relaxing `Executable.antt:166` (owned by [`/quest/m2/linux-seccomp-and-scm-rights.md`](/quest/m2/linux-seccomp-and-scm-rights.md)), duplicating general `sendmsg`/`recvmsg` cmsg framing (already landed in [PR #25](https://github.com/kixel-ai/rattle/pull/25)), or spawning child processes (owned by [`/quest/m4/std-process-command.md`](/quest/m4/std-process-command.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ separate `AF_UNIX` `SCM_RIGHTS` fd passing from typed `seccomp` filter building into its own parallel `m2` quest so `SCM_RIGHTS` runs immediately on top of merged PR `#25` without blocking on `seccomp`'s `Executable.antt` refinement proof.

- **Build on PR `#25`'s existing `x86-user` model, `cmsg` I/O, and descriptor accounting:**
  - [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:635-649`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L635-L649) models `sendmsg`/`recvmsg` `SCM_RIGHTS` control data, [`rattle/logic/linux/descriptors/src/Table.antt:85-109`](/rattle/logic/linux/descriptors/src/Table.antt#L85-L109) already accounts each descriptor received via `SCM_RIGHTS` as a newly opened descriptor, and [`rattle/library/std/src/io/messages.rt:58-198`](/rattle/library/std/src/io/messages.rt#L58-L198) already exposes proved `send_message_with` and `receive_message_with`.
  - Enforce `MSG_CMSG_CLOEXEC` on `recvmsg` whenever `SCM_RIGHTS` control space is provided, and extend `AreFiles` / owned-descriptor sets in [`rattle/library/std/specs/System/Files.antt`](/rattle/library/std/specs/System/Files.antt#L125-L132) and [`rattle/library/std/specs/Lemmas/Descriptors.antt`](/rattle/library/std/specs/Lemmas/Descriptors.antt#L75) over `Table.antt`'s `SCM_RIGHTS` accounting so received descriptors cannot silently alias or violate closed-fd invariants.
  - Handle truncated (`MSG_CTRUNC`), partial, or empty control buffers cleanly without leaking any descriptor opened by the kernel.
- **Safe `std::os::linux::net` wrappers & hosted ABI parity:**
  - Expose safe `send_fds` and `recv_fds` wrappers in [`rattle/library/std/src/os/linux/net.rt`](/rattle/library/std/src/os/linux/net.rt) (strictly `#[partial] #[unconfined]`) returning owned `OwnedFd` / `File` handles rather than unchecked raw integers.
  - Coordinate ABI parity with `mir2llvm`'s `hosted.c` ([`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) if any `rattle/logic/` or compiler file changes.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native `x86_64-linux` integration tests passing pipe and socket descriptors across an `AF_UNIX` `socketpair`, verifying `FD_CLOEXEC` via `F_GETFD`, confirming I/O over the received descriptor, and exercising clean close/drop and `MSG_CTRUNC` / empty-control edge cases.

## Related

- [Add proven Linux cmsg control data for sendmsg and recvmsg](https://github.com/kixel-ai/rattle/pull/25) - merged control-buffer framing and `Table.antt` `SCM_RIGHTS` descriptor accounting this quest builds on
- [Expose typed Linux seccomp filter builder](/quest/m2/linux-seccomp-and-scm-rights.md) - sibling `m2` privilege-separation quest split for parallel execution
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` `hosted.c` support for `SCM_RIGHTS`
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - complementary `m4` privilege-separation/process-spawning quest

## Hosts

- linux
- x86_64 - proves `std` + `//compiler:proved` + `//compiler:verdicts` and runs native Linux `AF_UNIX` `SCM_RIGHTS` tests
