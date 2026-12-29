# [M] Model core Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers

## Goal

Model core Linux `io_uring` buffer-ownership and submission/completion semantics (`io_uring_setup` with setup flags `SINGLE_ISSUER | DEFER_TASKRUN | COOP_TASKRUN | TASKRUN_FLAG | CQSIZE`, `io_uring_enter`, shared SQ/CQ rings, and core single-shot/control opcodes `NOP`, `SENDMSG`, `RECVMSG`, `POLL_ADD`, `TIMEOUT`, `ASYNC_CANCEL`) at Rattle's MIR separation-logic level and expose proven additive `std::os::linux::io_uring` wrappers executed via `kixel-ai/rattle2`'s `mir2llvm` hosted Linux runtime (`hosted.c`), enabling `moq-uring` and `native-quic-relay` to run zero-copy async UDP/QUIC I/O with proved buffer ownership and zero new axioms.

Non-goals: native x86-64 reachability-gated link-refusal classification for unmodeled host syscalls (split into parallel quest [`/quest/m2/reachability-gated-syscall-refusal.md`](/quest/m2/reachability-gated-syscall-refusal.md)), provided buffer rings (`PBUF_RING`), multishot `recvmsg` (`IORING_OP_RECVMSG_MULTI`), and `IORING_OP_FUTEX_WAIT` (split into follow-up quest [`/quest/m2/linux-io-uring-pbuf-multishot-futex.md`](/quest/m2/linux-io-uring-pbuf-multishot-futex.md)), modeling asynchronous kernel-shared `io_uring` ring memory in Lean+AnTT `x86-model/x86-user` or verified native x86-64 linking short-term, adding multi-request `sendmmsg`/`recvmmsg` MIR semantics (dropped in favor of single-`sendmsg` UDP GSO + `io_uring`), or adding new surface language features.

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10), amended via `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`):
- ✅ Split `#10` into near-term `m1` `setsockopt` / `cmsg` quests ([PR #14](https://github.com/kixel-ai/rattle/pull/14)) and core `io_uring` in `m2` (which owns `Closes #10`), dropping multi-request `sendmmsg`/`recvmmsg` in favor of single-`sendmsg` UDP GSO + `io_uring`.
- ✅ Under our LLVM-first short-term backend strategy, model `io_uring` at the MIR separation-logic level and execute via `mir2llvm`'s hosted runtime (`hosted.c`, [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597)), refusing verified native x86-64 linking when `io_uring` is reached until `x86-model` covers `io_uring`.
- ✅ Split `[L]` `linux-io-uring.md` into three `[S]`/`[M]` quests: parallel [`/quest/m2/reachability-gated-syscall-refusal.md`](/quest/m2/reachability-gated-syscall-refusal.md) (native x86-64 link refusal for unmodeled host syscalls), this narrowed `[M]` core `io_uring` MIR ownership + wrappers quest, and follow-up [`/quest/m2/linux-io-uring-pbuf-multishot-futex.md`](/quest/m2/linux-io-uring-pbuf-multishot-futex.md) (`PBUF_RING` / `RECVMSG_MULTI` / `FUTEX_WAIT`).

- **MIR shared-ring memory design gate (`rattle/logic/semantics/`, `rattle/logic/sep/`):**
  - Currently [`rattle/logic/semantics/README.md`](/rattle/logic/semantics/README.md#L110-L121) leaves shared mappings unmodeled and restricts system calls to synchronous operand buffers. As the first step, design how kernel-shared SQ/CQ rings and asynchronous in-flight buffer ownership fit into `rattle/logic/semantics/` and `rattle/logic/sep/` without breaking `rattle/compiler/backend/refinement/` (`IsCompiledFrom`) for programs that do not call `io_uring`.
  - **Stop-or-split gate:** if extending MIR memory/refinement rules for asynchronous shared-ring I/O proves disproportionate, stop and ask the maintainer before implementing the rest rather than silently widening the hosted runtime trust boundary.
- **Core MIR separation-logic & ownership model (`rattle/logic/semantics/`, `rattle/logic/sep/`, `rattle/logic/linux/`, `rattle/compiler/proving/prover/`):**
  - Model `io_uring` ring state and asynchronous in-flight buffer ownership in MIR semantics and separation logic (`rattle/logic/semantics/denotation/src/Platform.antt`, `rattle/logic/sep/`, `rattle/logic/linux/descriptors/src/Table.antt` recording `io_uring_setup` as creating a descriptor): submitting an SQE transfers ownership of its referenced buffers to the ring until a matching CQE is reaped after completion or cancellation, preventing concurrent userspace aliasing or deallocation while the kernel holds the buffer.
  - Cover the core setup flags (`IORING_SETUP_SINGLE_ISSUER`, `IORING_SETUP_DEFER_TASKRUN`, `IORING_SETUP_COOP_TASKRUN`, `IORING_SETUP_TASKRUN_FLAG`, `IORING_SETUP_CQSIZE`) and core SQE opcodes (`IORING_OP_NOP`, `IORING_OP_SENDMSG`, `IORING_OP_RECVMSG`, `IORING_OP_POLL_ADD`, `IORING_OP_TIMEOUT`, `IORING_OP_ASYNC_CANCEL`) with an explicit opcode/argument guard on SQE construction. Leave `IORING_OP_CLOSE` out so ring operations cannot close descriptors behind `Table.antt`'s back.
  - Define clean teardown as cancelling and reaping every in-flight operation before returning buffer ownership or closing the ring fd.
  - Gate executable verdicts on `--mir` whenever a program reaches `io_uring` syscalls (following [`/quest/m4/std-process-command.md`](/quest/m4/std-process-command.md)'s per-program prover table pattern so existing verified x86-64 executable theorems stay unchanged).
- **Documentation & additive `std::os::linux::io_uring` wrappers (`rattle/library/std/`):**
  - Document the exact trust boundary (proved MIR ownership & safety checked by AnTT; native execution via `mir2llvm` hosted Linux runtime; refused for verified native x86-64 executables until `x86-model` models `io_uring`) in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L521), and [`rattle/library/std/README.md`](/rattle/library/std/README.md).
  - Expose safe, proven `std::os::linux::io_uring` ring setup (with typed setup flags), SQE submission (enforcing the modeled opcode/argument guard), cancellation, CQE reaping, and clean teardown APIs under `rattle/library/std/src/os/linux/`.
  - Coordinate the MIR syscall ABI contract with [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) (`mir2llvm/src/hosted.c`) so exported MIR executes directly on `x86_64-linux` and `aarch64-linux`.
- **Verification & bootstrap:**
  - Add negative prover/backend tests confirming `library/std` compiles cleanly with `object --baseline`, verified native x86-64 verdicts/linking of a program that reaches `io_uring` fail loudly, and `--mir` proving succeeds with zero axioms.
  - Add MIR-interpreter / mock-world tests exercising buffer ownership transfer, `SENDMSG`/`RECVMSG`, cancellation, and teardown, plus end-to-end loopback UDP verification via `mir2llvm` once [`kixel-ai/rattle2#597`](https://github.com/kixel-ai/rattle2/issues/597) lands.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Closes

- https://github.com/kixel-ai/rattle/issues/10

## Related

- [Classify reached unmodeled host-syscall relocations as Refusal::Unsupported at native x86-64 link](/quest/m2/reachability-gated-syscall-refusal.md) - parallel `m2` backend/linker prerequisite classifying reached unmodeled host-syscall relocations
- [Add io_uring provided buffer rings, multishot recvmsg, and futex waits](/quest/m2/linux-io-uring-pbuf-multishot-futex.md) - follow-up `m2` quest adding `PBUF_RING`, `IORING_OP_RECVMSG_MULTI`, and `IORING_OP_FUTEX_WAIT`
- [Import #10 (batched UDP), #11 (32-bit proofs), and #12 (crate scaling)](https://github.com/kixel-ai/rattle/pull/14) - covers the `setsockopt` and `cmsg` portion of `#10` in `m1`
- [mir2llvm: hosted Linux runtime support for io_uring, SCM_RIGHTS, and std::process::Command](https://github.com/kixel-ai/rattle2/issues/597) - companion `rattle2` hosted runtime shims executing the modeled `io_uring` MIR calls on Linux

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `logic/linux` + `std` + `//compiler:proved` require x86-64 Linux
