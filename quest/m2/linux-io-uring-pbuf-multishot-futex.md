# [M] Add io_uring provided buffer rings, multishot recvmsg, and futex waits

## Goal

Extend [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)'s core MIR `io_uring` shared-ring ownership model and `std::os::linux::io_uring` wrappers with the remaining high-throughput `moq-uring` relay primitives—provided buffer rings (`IORING_REGISTER_PBUF_RING` / `IORING_UNREGISTER_PBUF_RING`), multishot `recvmsg` (`IORING_OP_RECVMSG_MULTI` with `IOSQE_BUFFER_SELECT`, `IORING_CQE_F_MORE`, and `IORING_CQE_F_BUFFER`), and `IORING_OP_FUTEX_WAIT`—with full zero-axiom MIR ownership proofs and ABI parity with `kixel-ai/rattle2`'s `mir2llvm` hosted Linux runtime ([`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)).

Non-goals: core `io_uring_setup`/`io_uring_enter` ring ownership and single-shot opcodes (owned by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)), native x86-64 reachability-gated link refusal (owned by [`/quest/m2/reachability-gated-syscall-refusal.md`](/quest/m2/reachability-gated-syscall-refusal.md)), Lean+AnTT `x86-model/x86-user` async ring modeling, or `IORING_OP_CLOSE` (excluded so ring operations cannot close descriptors behind `Table.antt`'s back).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ split `PBUF_RING`, `IORING_OP_RECVMSG_MULTI`, and `IORING_OP_FUTEX_WAIT` into a follow-up `[M]` quest after core `io_uring` ring ownership lands—following the exact split boundary anticipated in [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md) so core `io_uring` shrinks from `[L]` to `[M]`.

- **MIR separation-logic & buffer-ring ownership extensions (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`):**
  - Model `io_uring_register` for `IORING_REGISTER_PBUF_RING` and `IORING_UNREGISTER_PBUF_RING`, tracking ownership of registered buffer-ring slabs so buffers leased to the kernel cannot be read, mutated, or deallocated by userspace until returned via a CQE carrying `IORING_CQE_F_BUFFER` (and ring teardown requires draining active multishot requests and unregistering provided buffer rings first).
  - Extend the modeled SQE opcode/argument guard with `IORING_OP_RECVMSG_MULTI` (with `IOSQE_BUFFER_SELECT`, handling multi-CQE `IORING_CQE_F_MORE` lifetimes until final completion or cancellation) and `IORING_OP_FUTEX_WAIT`.
- **Safe `std::os::linux::io_uring` wrappers & docs (`rattle/library/std/`):**
  - Expose safe, proven provided-buffer-ring registration, buffer replenishment, multishot `recvmsg` submission/reaping (`IORING_CQE_F_MORE` / `IORING_CQE_F_BUFFER`), and `FUTEX_WAIT` submission APIs in `rattle/library/std/src/os/linux/`.
  - Keep ABI parity with [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) (`mir2llvm/src/hosted.c`) and update [`rattle/library/std/README.md`](/rattle/library/std/README.md) and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **Verification & bootstrap:**
  - Add MIR-interpreter / mock-world tests exercising `PBUF_RING` registration and replenishment, multishot `RECVMSG_MULTI` (`IORING_CQE_F_MORE` + `IORING_CQE_F_BUFFER`), `FUTEX_WAIT`, cancellation, and clean unregister-before-teardown, plus negative tests verifying unreturned leased buffers cannot be aliased or freed early.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Required

- [Model core Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md) - establishes MIR async shared-ring semantics, descriptor accounting, and base `io_uring_setup`/`io_uring_enter` ring types

## Related

- [Add Linux io_uring, batched UDP (sendmmsg/recvmmsg), and UDP offload/metadata socket options to std::os::linux](https://github.com/kixel-ai/rattle/issues/10) - base `io_uring` issue (`Closes` owned by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md))
- [Classify reached unmodeled host-syscall relocations as Refusal::Unsupported at native x86-64 link](/quest/m2/reachability-gated-syscall-refusal.md) - native x86-64 link refusal for MIR-only syscalls
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted runtime shims executing `PBUF_RING`, `RECVMSG_MULTI`, and `FUTEX_WAIT`

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `logic/linux` + `std` + `//compiler:proved` require x86-64 Linux
