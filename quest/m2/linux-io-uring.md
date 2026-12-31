# [L] Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers

## Goal

Model Linux `io_uring` buffer-ownership and submission/completion semantics (`io_uring_setup`, `io_uring_enter`, `io_uring_register`, shared SQ/CQ rings, provided buffer rings, multishot `IORING_OP_RECVMSG` with `IORING_RECV_MULTISHOT`, and futex waits) at Rattle's MIR separation-logic level and expose proven additive `std::os::linux::io_uring` wrappers executed via `kixel-ai/rattle2`'s `mir2llvm` hosted Linux runtime (`hosted.c`), enabling `moq-uring` and `native-quic-relay` to run zero-copy async UDP/QUIC I/O with proved buffer ownership and zero new axioms.

Non-goals: modeling asynchronous kernel-shared `io_uring` ring memory in Lean+AnTT `x86-model/x86-user` or verified native x86-64 linking short-term (explicitly refused at link time when reached until `x86-model` models `io_uring`), adding multi-request `sendmmsg`/`recvmmsg` MIR semantics (dropped in favor of single-`sendmsg` UDP GSO + `io_uring`), or adding new surface language features.

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10), amended via `/quest-plan`):
- ✅ Split `#10` into near-term `m1` `setsockopt` / `cmsg` quests ([PR #14](https://github.com/kixel-ai/rattle/pull/14)) and this `[L]` `m2` quest for `io_uring` (which owns `Closes #10`).
- ✅ Expand `io_uring` scope to include `moq-uring`'s production primitives (`IORING_OP_RECVMSG` with `IORING_RECV_MULTISHOT` + `IOSQE_BUFFER_SELECT`, `IORING_REGISTER_PBUF_RING`/`UNREGISTER_PBUF_RING`, `IORING_OP_FUTEX_WAIT`, setup flags `IORING_SETUP_SINGLE_ISSUER | DEFER_TASKRUN | COOP_TASKRUN | TASKRUN_FLAG | CQSIZE`) and **drop multi-request `sendmmsg`/`recvmmsg`** since single-`sendmsg` UDP GSO + `io_uring` covers high-throughput packet batching (rejected: separate multi-request MIR quest for `sendmmsg`/`recvmmsg`; minimal `io_uring` first).
- ✅ Under our LLVM-first short-term backend strategy, model `io_uring` at the MIR separation-logic level and execute via `mir2llvm`'s hosted runtime (`hosted.c`, [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)), refusing verified native x86-64 linking when `io_uring` is reached until `x86-model` covers `io_uring` (supersedes full Lean+AnTT `x86-model/x86-user` async modeling in `m2`; rejected: full `x86-model` modeling now).

Decided 2026-12-28 (afk, /quest-afk): [PR #57](https://github.com/kixel-ai/rattle/pull/57) covers the native link prerequisite split out by [PR #87](https://github.com/kixel-ai/rattle/pull/87). A native link can discard unused host calls and reports `Refusal::Unsupported` for a reached one without a runtime routine. At the stop-or-split gate, keep the MIR model, safe API, hosted ABI coordination and `Closes #10` here.

- **Shared memory design gate**. [MIR leaves shared mappings unmodeled](/rattle/logic/semantics/README.md#L110-L121). [`map_pages`](/rattle/logic/semantics/language/src/MemoryOp.antt) only allocates zeroed pages. [`start_call` and `await_reply`](/rattle/logic/semantics/machine/src/World.antt) perform plain accesses by the calling thread and have no means of writing a completion after the reply. [`buffers_after`](/rattle/logic/sep/src/State/Calls.antt) gives back the buffers on that reply. A numeric address passed via `with_usize` gives [`footprint_of`](/rattle/logic/specs/src/SystemCalls.antt) no buffer at all. Even a proof of those contracts would miss asynchronous writes.
  - Stop until the maintainer chooses the shared-memory design below. If the core ownership proof lands cleanly but `PBUF_RING`, multishot receive and `FUTEX_WAIT` push the PR past `[L]`, split those extensions into a follow-up quest.
  - With the [planned passthrough runtime](https://github.com/kixel-ai/snek/blob/main/quest/m21/hosted-linux-io-uring-and-x64-runner.md), prove fd-backed mappings, kernel progress between user steps, and publication and observation of SQ/CQ indices with release/acquire ordering. Include the new steps in the separation-logic adequacy proof and show that the native platform still refines the synchronous case. Check [the in-flight call argument](/rattle/compiler/backend/refinement/linux/lemmas/InFlight.antt) and the optimizer's treatment of memory accesses.
  - Each pending operation and provided slab needs exclusive ownership of its actual byte ranges. A CQE may return only a buffer leased from that operation's group, including on its final shot. Test a forged CQE for a second request that names the first request's buffer. Also test two live requests in one group, cancellation with a later target completion, and failed unregister retaining the loan. Dropping or leaking a handle must never release storage still accessible to Linux.
  - Check layouts against the Linux UAPI. Multishot receive uses `IORING_OP_RECVMSG` with `IORING_RECV_MULTISHOT` in `ioprio` and `IOSQE_BUFFER_SELECT`. The provided-ring tail overlays the first buffer's reserved field. Use a page-aligned backing allocation and a 32-bit `ring_entries` in `io_uring_buf_reg`.
- **MIR separation-logic & ownership model (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`):**
  - Model `io_uring` ring state and asynchronous in-flight buffer ownership in MIR semantics and separation logic (`rattle/logic/semantics/denotation/src/Platform.antt`, `rattle/logic/sep/`, `rattle/logic/linux/descriptors/src/Table.antt` recording `io_uring_setup` as creating a descriptor): submitting an SQE transfers ownership of its referenced buffers (and registered buffer-ring slabs) to the ring until a matching CQE is reaped after completion or cancellation, preventing concurrent userspace aliasing or deallocation while the kernel holds the buffer.
  - Cover the `moq-uring` / QUIC-relay opcode, flag, & registration subset with an explicit opcode, `sqe->flags`, and `sqe->ioprio` / op-flags guard on SQE construction:
    - Setup flags: `IORING_SETUP_SINGLE_ISSUER`, `IORING_SETUP_DEFER_TASKRUN`, `IORING_SETUP_COOP_TASKRUN`, `IORING_SETUP_TASKRUN_FLAG`, `IORING_SETUP_CQSIZE`.
    - Registration ops: `IORING_REGISTER_PBUF_RING` and `IORING_UNREGISTER_PBUF_RING` (modeling provided buffer ring ownership so buffers leased by the kernel cannot be touched until returned via `IORING_CQE_F_BUFFER`, and ring teardown requires draining/unregistering first).
    - SQE opcodes & multishot flags: `IORING_OP_NOP`, `IORING_OP_SENDMSG`, `IORING_OP_RECVMSG` (both single-shot and multishot via `IORING_RECV_MULTISHOT` in `sqe->ioprio` combined with `IOSQE_BUFFER_SELECT` in `sqe->flags`), `IORING_OP_POLL_ADD`, `IORING_OP_TIMEOUT`, `IORING_OP_ASYNC_CANCEL`, and `IORING_OP_FUTEX_WAIT`. Explicitly validate `sqe->flags`, `sqe->ioprio` (for `IORING_OP_RECVMSG`), `sqe->len` (for `IORING_OP_POLL_ADD`, rejecting `IORING_POLL_ADD_MULTI`), and `sqe->timeout_flags` (for `IORING_OP_TIMEOUT`, rejecting `IORING_TIMEOUT_MULTISHOT`), and keep single-shot `IORING_OP_RECVMSG` ownership proofs strictly disjoint from `IORING_RECV_MULTISHOT` / `IOSQE_BUFFER_SELECT` so a caller cannot bypass single-completion ownership by setting a multishot bit. Leave `IORING_OP_CLOSE` out so ring operations cannot close descriptors behind `Table.antt`'s back.
  - Define clean teardown as cancelling and reaping every in-flight operation (including multishot requests) and unregistering provided buffer rings before returning buffer ownership or closing the ring fd.
- **Documentation & additive `std::os::linux::io_uring` wrappers (`rattle/library/std/`):**
  - Document the exact trust boundary (proved MIR ownership & safety checked by AnTT; native execution via `mir2llvm` hosted Linux runtime; reachability-gated `Refusal::Unsupported` in verified native x86-64 linking until `x86-model` models `io_uring`) in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L521), and [`rattle/library/std/README.md`](/rattle/library/std/README.md).
  - Expose safe, proven `std::os::linux::io_uring` ring setup (with typed setup flags), provided buffer-ring registration/replenishment, SQE submission (enforcing the modeled opcode/flags/`ioprio` guard), cancellation, CQE reaping (handling `IORING_CQE_F_MORE` and `IORING_CQE_F_BUFFER` for multishot `IORING_OP_RECVMSG`), and clean teardown APIs under `rattle/library/std/src/os/linux/`.
  - Coordinate the MIR syscall ABI contract with [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) (`mir2llvm/src/hosted.c`) so exported MIR executes directly on `x86_64-linux` and `aarch64-linux`.
- **Verification & bootstrap:**
  - Extend the [baseline](/rattle/tests/unproved/refusals.sh) and [incremental](/rattle/tests/unproved/sessions.sh) fixtures to use the real `library/std` wrappers. Check that MIR proves with zero new axioms, that ordinary programs still link, and that the verified native link refuses a reached wrapper with `Refusal::Unsupported`.
  - Add MIR-interpreter / mock-world tests exercising buffer ownership transfer, multishot `IORING_OP_RECVMSG` (`IORING_RECV_MULTISHOT` + `IOSQE_BUFFER_SELECT`) + `PBUF_RING` replenishment, `FUTEX_WAIT`, rejection of unmodeled multishot flags (`IORING_POLL_ADD_MULTI`, `IORING_TIMEOUT_MULTISHOT`), cancellation, and teardown, plus end-to-end loopback UDP verification via `mir2llvm` once [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) lands.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Waiting

- Maintainer: Which shared-memory design should the MIR ownership proof cover before exposing safe wrappers?
  - Model fd-backed mappings and independent kernel steps in MIR (Recommended) - keeps the passthrough ABI in the companion runtime and makes the races visible to proofs, at the cost of updating machine, separation, optimization and refinement proofs.
  - Give the hosted runtime exclusive ownership of the mappings - expose checked publish and reap operations to MIR, specify transfer of the payload byte ranges separately, and revise the companion runtime plan and trust boundary.

## Closes

- [#10](https://github.com/kixel-ai/rattle/issues/10)

## Related

- [Import #10 (batched UDP), #11 (32-bit proofs), and #12 (crate scaling)](https://github.com/kixel-ai/rattle/pull/14) - covers the `setsockopt` and `cmsg` portion of `#10` in `m1`
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted runtime shims executing the modeled `io_uring` MIR calls on Linux

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `logic/linux` + `std` + `//compiler:proved` require x86-64 Linux
