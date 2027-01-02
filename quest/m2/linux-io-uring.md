# [M] Model core Linux io_uring shared-mapping ownership in MIR and add proven std::os::linux::io_uring wrappers

## Goal

Model Linux `io_uring` fd-backed shared SQ/CQ ring mappings, independent kernel completion steps, and core asynchronous buffer-ownership semantics (`io_uring_setup`, `io_uring_enter`, `io_uring_register`, single-shot `IORING_OP_NOP`, `IORING_OP_SENDMSG`, `IORING_OP_RECVMSG`, `IORING_OP_POLL_ADD`, `IORING_OP_TIMEOUT`, and `IORING_OP_ASYNC_CANCEL`) at Rattle's MIR separation-logic level and expose proven additive `std::os::linux::io_uring` wrappers executed via `kixel-ai/rattle2`'s `mir2llvm` hosted Linux runtime (`hosted.c`), with zero new axioms and reachability-gated `Refusal::Unsupported` on native x86-64 linking.

Non-goals: provided buffer rings (`IORING_REGISTER_PBUF_RING`/`UNREGISTER_PBUF_RING`), multishot `IORING_OP_RECVMSG` (`IORING_RECV_MULTISHOT` + `IOSQE_BUFFER_SELECT`), `IORING_OP_FUTEX_WAIT`, or production `IORING_SETUP_*` tuning flags (split into [`/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md`](/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md), which owns `## Closes #10`), modeling asynchronous `io_uring` in Lean+AnTT `x86-model/x86-user` short-term, or adding multi-request `sendmmsg`/`recvmmsg` MIR semantics (dropped in favor of UDP GSO + `io_uring`).

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10)), amended 2027-01-01 (maintainer, `/quest-plan` vision backlog audit):
- ✅ Model **fd-backed shared mappings and independent kernel steps in MIR** (preserving the passthrough ABI in `kixel-ai/rattle2`'s hosted runtime and making SQ/CQ release/acquire races visible to proofs; rejected: giving the hosted runtime exclusive ownership of the mappings behind checked publish/reap ops).
- ✅ Split the former `[L]` quest into two independently landable `[M]` quests: this core MIR shared-mapping/ownership + single-shot `io_uring` foundation, followed by [`/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md`](/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md) (`PBUF_RING`, multishot `RECVMSG`, `FUTEX_WAIT`, `SETUP_*` flags, and `## Closes #10`).
- ✅ Under our LLVM-first short-term backend strategy, execute via `mir2llvm`'s hosted runtime (`hosted.c`, [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)) while native verified x86-64 linking discards unused host calls and reports `Refusal::Unsupported` for reached `io_uring` calls (already landed in [PR `#57`](https://github.com/kixel-ai/rattle/pull/57)).

- **1. MIR fd-backed shared mappings & independent kernel step model (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`, `rattle/compiler/backend/refinement/linux/`):**
  - Extend [`rattle/logic/semantics/language/src/MemoryOp.antt`](/rattle/logic/semantics/language/src/MemoryOp.antt), [`rattle/logic/semantics/machine/src/World.antt`](/rattle/logic/semantics/machine/src/World.antt), [`rattle/logic/semantics/denotation/src/Platform.antt`](/rattle/logic/semantics/denotation/src/Platform.antt), and [`rattle/logic/sep/src/State/Calls.antt`](/rattle/logic/sep/src/State/Calls.antt) to model fd-backed ring mappings, asynchronous kernel completion steps interleaved between user steps, and publication/observation of SQ/CQ indices with release/acquire ordering.
  - Update the separation-logic adequacy proof, check [`rattle/compiler/backend/refinement/linux/lemmas/InFlight.antt`](/rattle/compiler/backend/refinement/linux/lemmas/InFlight.antt) and the optimizer's treatment of shared-mapping accesses, and prove that the native synchronous Linux platform still refines the synchronous subset with zero regressions.
  - Record `io_uring_setup` as creating a descriptor in [`rattle/logic/linux/descriptors/src/Table.antt`](/rattle/logic/linux/descriptors/src/Table.antt). Model exclusive per-request byte-range ownership transfer on SQE submission until a matching CQE is reaped after completion or cancellation so userspace can never alias or free a buffer still accessible to the kernel (including when a ring handle is dropped or leaked).
  - Validate SQE opcodes and flags strictly on construction for the core subset (`IORING_OP_NOP`, single-shot `IORING_OP_SENDMSG`, single-shot `IORING_OP_RECVMSG`, `IORING_OP_POLL_ADD` rejecting `IORING_POLL_ADD_MULTI`, `IORING_OP_TIMEOUT` rejecting `IORING_TIMEOUT_MULTISHOT`, `IORING_OP_ASYNC_CANCEL`), explicitly excluding `IORING_OP_CLOSE` so ring operations cannot close descriptors behind `Table.antt`'s back.
- **2. Safe `std::os::linux::io_uring` wrappers & threat-model documentation (`rattle/library/std/`, `rattle/docs/`):**
  - Expose safe, proven `std::os::linux::io_uring` ring setup, single-shot SQE submission, cancellation, CQE reaping, and clean teardown (cancelling/reaping all in-flight operations before returning buffers or closing the ring fd) under `rattle/library/std/src/os/linux/`.
  - Document the exact trust boundary (proved MIR ownership & safety checked by AnTT; native execution via `mir2llvm` hosted Linux runtime; reachability-gated `Refusal::Unsupported` in verified native x86-64 linking) in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L521), and [`rattle/library/std/README.md`](/rattle/library/std/README.md).
- **3. Verification:**
  - Extend [`rattle/tests/unproved/refusals.sh`](/rattle/tests/unproved/refusals.sh) and [`rattle/tests/unproved/sessions.sh`](/rattle/tests/unproved/sessions.sh) to exercise the real `library/std` wrappers (confirming MIR proves with zero new axioms, ordinary programs still link, and native linking refuses a reached wrapper with `Refusal::Unsupported`).
  - Add MIR-interpreter / mock-world tests exercising buffer-ownership transfer, forged-CQE rejection (second request naming first request's buffer), cancellation with late completion, rejection of unmodeled multishot flags, and clean teardown.
  - Run `quest test --tier pr` and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms.

## Related

- [#10](https://github.com/kixel-ai/rattle/issues/10) - parent issue (closed by [`/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md`](/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md))
- [Add io_uring PBUF_RING, multishot RECVMSG, FUTEX_WAIT, and setup flags](/quest/m2/linux-io-uring-pbuf-multishot-and-futex.md) - follow-up `[M]` quest completing `moq-uring`'s production primitives and closing `#10`
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted runtime shims executing the modeled `io_uring` MIR calls on Linux

## Hosts

- linux
- x86_64 - proves `logic/semantics`, `logic/sep`, `logic/linux`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
