# [M] Add io_uring PBUF_RING, multishot RECVMSG, FUTEX_WAIT, and setup flags

## Goal

Extend [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)'s proved MIR `io_uring` ownership model and `std::os::linux::io_uring` wrappers with `moq-uring`'s production zero-copy primitives—provided buffer rings (`IORING_REGISTER_PBUF_RING` / `IORING_UNREGISTER_PBUF_RING`), multishot `IORING_OP_RECVMSG` (`IORING_RECV_MULTISHOT` in `sqe->ioprio` + `IOSQE_BUFFER_SELECT` in `sqe->flags`, handling `IORING_CQE_F_MORE` and `IORING_CQE_F_BUFFER`), `IORING_OP_FUTEX_WAIT`, and typed setup flags (`IORING_SETUP_SINGLE_ISSUER | DEFER_TASKRUN | COOP_TASKRUN | TASKRUN_FLAG | CQSIZE`)—completing [`#10`](https://github.com/kixel-ai/rattle/issues/10) with zero new axioms.

Non-goals: duplicating the core fd-backed shared-mapping MIR semantics, adequacy proof, or single-shot opcodes (owned by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)), adding `IORING_OP_CLOSE`, or modeling `io_uring` in Lean+AnTT `x86-model/x86-user` short-term.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ split `PBUF_RING`, multishot `IORING_OP_RECVMSG`, `IORING_OP_FUTEX_WAIT`, and production `IORING_SETUP_*` flags out of the former `[L]` `linux-io-uring.md` into this independently landable `[M]` quest owning `## Closes #10` (rejected: keeping a monolithic `[L]` quest).

- **1. Provided buffer-ring ownership & multishot `RECVMSG` semantics (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`):**
  - Model `IORING_REGISTER_PBUF_RING` and `IORING_UNREGISTER_PBUF_RING` against Linux UAPI layouts (page-aligned backing allocation, 32-bit `ring_entries` in `io_uring_buf_reg`, provided-ring tail overlaying the first buffer's reserved field): registered buffer slabs are leased exclusively to their buffer group until a CQE returns a specific buffer ID via `IORING_CQE_F_BUFFER`, failed unregister retains the loan, and ring teardown requires draining/unregistering before reclaiming slab storage.
  - Model multishot `IORING_OP_RECVMSG` (`IORING_RECV_MULTISHOT` in `sqe->ioprio` combined with `IOSQE_BUFFER_SELECT` in `sqe->flags`) strictly disjoint from single-shot `IORING_OP_RECVMSG` ownership proofs: a CQE may return only a buffer leased from that operation's group (including on its final shot without `IORING_CQE_F_MORE`), and multiple live requests in one buffer group cannot alias returned buffers.
  - Model `IORING_OP_FUTEX_WAIT` and typed setup flags (`IORING_SETUP_SINGLE_ISSUER`, `IORING_SETUP_DEFER_TASKRUN`, `IORING_SETUP_COOP_TASKRUN`, `IORING_SETUP_TASKRUN_FLAG`, `IORING_SETUP_CQSIZE`).
- **2. Safe `std::os::linux::io_uring` APIs & verification (`rattle/library/std/`):**
  - Expose safe, proven `std::os::linux::io_uring` APIs for typed setup flags, provided buffer-ring registration/replenishment/unregistration, multishot `recvmsg` submission & `IORING_CQE_F_MORE`/`IORING_CQE_F_BUFFER` CQE reaping, and `futex_wait`.
  - Add MIR-interpreter / mock-world tests exercising `PBUF_RING` replenishment, two live requests sharing a buffer group, forged-CQE rejection across buffer groups, failed unregister retaining the loan, multishot `RECVMSG` cancellation + late completion, and `FUTEX_WAIT`, plus loopback UDP verification via `mir2llvm` once [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) lands.
  - Run `quest test --tier pr` and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms.

## Required

- [Model core Linux io_uring shared-mapping ownership in MIR and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md) - lands the core fd-backed mapping MIR semantics, adequacy proof, and `std::os::linux::io_uring` ring foundation first

## Closes

- [#10](https://github.com/kixel-ai/rattle/issues/10)

## Related

- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted Linux runtime shims

## Hosts

- linux
- x86_64 - proves `logic/semantics`, `logic/sep`, `logic/linux`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
