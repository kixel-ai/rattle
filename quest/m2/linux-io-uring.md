# [L] Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers

## Goal

Model Linux `io_uring` buffer-ownership and submission/completion semantics (`io_uring_setup`, `io_uring_enter`, `io_uring_register`, shared SQ/CQ rings, provided buffer rings, multishot `recvmsg`, and futex waits) at Rattle's MIR separation-logic level and expose proven additive `std::os::linux::io_uring` wrappers executed via `kixel-ai/rattle2`'s `mir2llvm` hosted Linux runtime (`hosted.c`), enabling `moq-uring` and `native-quic-relay` to run zero-copy async UDP/QUIC I/O with proved buffer ownership and zero new axioms.

Non-goals: modeling asynchronous kernel-shared `io_uring` ring memory in Lean+AnTT `x86-model/x86-user` or verified native x86-64 linking short-term (explicitly refused at link time when reached until `x86-model` models `io_uring`), adding multi-request `sendmmsg`/`recvmmsg` MIR semantics (dropped in favor of single-`sendmsg` UDP GSO + `io_uring`), or adding new surface language features.

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10), amended via `/quest-plan`):
- ✅ Split `#10` into near-term `m1` `setsockopt` / `cmsg` quests ([PR #14](https://github.com/kixel-ai/rattle/pull/14)) and this `[L]` `m2` quest for `io_uring` (which owns `Closes #10`).
- ✅ Expand `io_uring` scope to include `moq-uring`'s production primitives (`IORING_OP_RECVMSG_MULTI`, `IORING_REGISTER_PBUF_RING`/`UNREGISTER_PBUF_RING`, `IORING_OP_FUTEX_WAIT`, setup flags `IORING_SETUP_SINGLE_ISSUER | DEFER_TASKRUN | COOP_TASKRUN | TASKRUN_FLAG | CQSIZE`) and **drop multi-request `sendmmsg`/`recvmmsg`** since single-`sendmsg` UDP GSO + `io_uring` covers high-throughput packet batching (rejected: separate multi-request MIR quest for `sendmmsg`/`recvmmsg`; minimal `io_uring` first).
- ✅ Under our LLVM-first short-term backend strategy, model `io_uring` at the MIR separation-logic level and execute via `mir2llvm`'s hosted runtime (`hosted.c`, [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)), refusing verified native x86-64 linking when `io_uring` is reached until `x86-model` covers `io_uring` (supersedes full Lean+AnTT `x86-model/x86-user` async modeling in `m2`; rejected: full `x86-model` modeling now).

- **MIR shared-ring memory & reachability-gated refusal design gate (`rattle/logic/semantics/`, `rattle/compiler/backend/`):**
  - Currently [`rattle/logic/semantics/README.md`](/rattle/logic/semantics/README.md#L110-L121) leaves shared mappings unmodeled and restricts system calls to synchronous operand buffers. As the first step, design how kernel-shared SQ/CQ rings and asynchronous in-flight buffer ownership fit into `rattle/logic/semantics/` and `rattle/logic/sep/` without breaking `rattle/compiler/backend/refinement/` (`IsCompiledFrom`) for programs that do not call `io_uring`.
  - **Stop-or-split gate:** if extending MIR memory/refinement rules for asynchronous shared-ring I/O proves disproportionate, stop and ask the maintainer before implementing the rest (and if core ring ownership lands cleanly but `PBUF_RING` / `RECVMSG_MULTI` / `FUTEX_WAIT` push the PR past `[L]`, split those extensions into a follow-up quest after core ring ownership).
  - Because [`rattle/bazel/rules.bzl:122`](/rattle/bazel/rules.bzl#L122) and [`rattle/bootstrap/steps.sh:165`](/rattle/bootstrap/steps.sh#L165) compile every function in `library/std` with `object --baseline` (and [`rattle/compiler/backend/build/objects/src/emitter.rt:368`](/rattle/compiler/backend/build/objects/src/emitter.rt#L368) treats any immediate baseline `Refusal` as a hard error), first add **reachability-gated refusal** (deferring `Refusal::Unsupported` for unmodeled host-syscall functions from per-function `object --baseline` compilation until executable linking checks whether a reached function invokes them) so `./bootstrap.sh build/rattle` and non-`io_uring` targets depending on `std` continue to build cleanly while native x86-64 linking still fails loud if `io_uring` is reached.
- **MIR separation-logic & ownership model (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`):**
  - Model `io_uring` ring state and asynchronous in-flight buffer ownership in MIR semantics and separation logic (`rattle/logic/semantics/denotation/src/Platform.antt`, `rattle/logic/sep/`, `rattle/logic/linux/descriptors/src/Table.antt` recording `io_uring_setup` as creating a descriptor): submitting an SQE transfers ownership of its referenced buffers (and registered buffer-ring slabs) to the ring until a matching CQE is reaped after completion or cancellation, preventing concurrent userspace aliasing or deallocation while the kernel holds the buffer.
  - Cover the `moq-uring` / QUIC-relay opcode & registration subset with an explicit opcode/argument guard on SQE construction:
    - Setup flags: `IORING_SETUP_SINGLE_ISSUER`, `IORING_SETUP_DEFER_TASKRUN`, `IORING_SETUP_COOP_TASKRUN`, `IORING_SETUP_TASKRUN_FLAG`, `IORING_SETUP_CQSIZE`.
    - Registration ops: `IORING_REGISTER_PBUF_RING` and `IORING_UNREGISTER_PBUF_RING` (modeling provided buffer ring ownership so buffers leased by the kernel cannot be touched until returned via `IORING_CQE_F_BUFFER`, and ring teardown requires draining/unregistering first).
    - SQE opcodes: `IORING_OP_NOP`, `IORING_OP_SENDMSG`, `IORING_OP_RECVMSG`, `IORING_OP_RECVMSG_MULTI` (with `IOSQE_BUFFER_SELECT`), `IORING_OP_POLL_ADD`, `IORING_OP_TIMEOUT`, `IORING_OP_ASYNC_CANCEL`, and `IORING_OP_FUTEX_WAIT`. Leave `IORING_OP_CLOSE` out so ring operations cannot close descriptors behind `Table.antt`'s back.
  - Define clean teardown as cancelling and reaping every in-flight operation (including multishot requests) and unregistering provided buffer rings before returning buffer ownership or closing the ring fd.
- **Documentation & additive `std::os::linux::io_uring` wrappers (`rattle/library/std/`):**
  - Document the exact trust boundary (proved MIR ownership & safety checked by AnTT; native execution via `mir2llvm` hosted Linux runtime; reachability-gated `Refusal::Unsupported` in verified native x86-64 linking until `x86-model` models `io_uring`) in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L521), and [`rattle/library/std/README.md`](/rattle/library/std/README.md).
  - Expose safe, proven `std::os::linux::io_uring` ring setup (with typed setup flags), provided buffer-ring registration/replenishment, SQE submission (enforcing the modeled opcode/argument guard), cancellation, CQE reaping (handling `IORING_CQE_F_MORE` and `IORING_CQE_F_BUFFER` for `RECVMSG_MULTI`), and clean teardown APIs under `rattle/library/std/src/os/linux/`.
  - Coordinate the MIR syscall ABI contract with [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) (`mir2llvm/src/hosted.c`) so exported MIR executes directly on `x86_64-linux` and `aarch64-linux`.
- **Verification & bootstrap:**
  - Add negative compiler/backend tests confirming `library/std` compiles cleanly with `object --baseline` while verified native x86-64 linking of a program that reaches `io_uring` fails cleanly with `Refusal::Unsupported` and MIR proving succeeds with zero axioms.
  - Add MIR-interpreter / mock-world tests exercising buffer ownership transfer, multishot `RECVMSG_MULTI` + `PBUF_RING` replenishment, `FUTEX_WAIT`, cancellation, and teardown, plus end-to-end loopback UDP verification via `mir2llvm` once [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) lands.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Closes

- https://github.com/kixel-ai/rattle/issues/10

## Related

- [Import #10 (batched UDP), #11 (32-bit proofs), and #12 (crate scaling)](https://github.com/kixel-ai/rattle/pull/14) - covers the `setsockopt` and `cmsg` portion of `#10` in `m1`
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted runtime shims executing the modeled `io_uring` MIR calls on Linux

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `logic/linux` + `std` + `//compiler:proved` require x86-64 Linux
