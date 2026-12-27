# [L] Model Linux io_uring in x86-model/logic and add proven std::os::linux wrappers

## Goal

Formally model Linux `io_uring` (`io_uring_setup`, `io_uring_enter`, `io_uring_register`, and the shared kernel↔userspace submission/completion ring memory ownership semantics) in `x86-model/x86-user` and `rattle/logic/linux`, and expose proven additive `std::os::linux::io_uring` wrappers so native x86-64 Rattle relays (such as `kixel-ai/rattle2`'s `native-quic-relay`) can execute ring-based async I/O without foreign C/Rust drivers or axioms.

Non-goals: adding new surface language features, implementing `io_uring` outside Linux x86-64, or blocking batched UDP (`sendmmsg`/`recvmmsg` + `setsockopt`, planned independently in `m1`).

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10)): ✅ split `#10` into (1) an `m1` `[M]` quest for batched UDP + `setsockopt` ([PR #14](https://github.com/kixel-ai/rattle/pull/14); already modeled in `x86-user`, with MIR multi-request work noted there), and (2) this separate `[L]` `m2` quest for `io_uring` (which owns `Closes #10`; rejected: deferring `io_uring` to a separate issue; closing `#10` to keep the C shim).

- **MIR semantics & backend refinement design gate (`rattle/logic/semantics/`, `rattle/compiler/backend/refinement/`):**
  - Currently [`rattle/logic/semantics/README.md`](/rattle/logic/semantics/README.md#L110-L125) leaves shared mappings unmodeled and restricts system calls to synchronous operand buffers, and [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt#L533-L548) excludes program `mmap`, shared memory, and calls where Linux writes memory after the syscall returns (and warns at lines 6–8 that no proof catches a vetted call violating compiler-theorem assumptions).
  - As the first step, design how asynchronous kernel memory accesses, shared SQ/CQ ring mappings, and an explicit opcode/argument guard on submitted SQEs (since SQE opcodes live in memory rather than syscall register operands) fit into `rattle/logic/semantics/` and carry through `rattle/compiler/backend/refinement/` (`IsCompiledFrom`). Include a stop-or-drop gate here: if extending `IsCompiledFrom` for async shared-ring I/O proves disproportionate, stop and ask the maintainer before implementing the rest.
- **Formal OS & memory model (`x86-model/x86-user/`):**
  - Add `io_uring_setup`, `io_uring_enter`, and `io_uring_register` syscall semantics in both Lean (`x86-model/x86-user/lean/`) and AnTT (`x86-model/x86-user/antt/`), covering `mmap`ped SQ/CQ ring regions, atomic head/tail visibility under x86-TSO, and ownership transfer of submitted buffers while operations are in flight (preventing concurrent userspace aliasing/deallocation until completion arrives in the CQ ring).
  - Restrict the initial supported opcode subset to the operations required by high-throughput QUIC relays plus clean cancellation: `IORING_OP_NOP`, `IORING_OP_SENDMSG`, `IORING_OP_RECVMSG`, `IORING_OP_POLL_ADD`, `IORING_OP_TIMEOUT`, and `IORING_OP_ASYNC_CANCEL` (or synchronous cancel via `io_uring_register`), leaving `IORING_OP_CLOSE` out of the first subset so ring operations do not close descriptors behind `rattle/logic/linux/descriptors/src/Table.antt`'s back. Define clean teardown as cancelling and reaping every in-flight operation before returning buffer ownership or closing the ring.
  - Document the exact modeled subset and assumptions in [`x86-model/x86-user/docs/CLAIM.md`](/x86-model/x86-user/docs/CLAIM.md), [`x86-model/x86-user/docs/COVERAGE.md`](/x86-model/x86-user/docs/COVERAGE.md#L33), and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
- **Rattle logic, locks, descriptor table & code generation (`rattle/logic/linux/`):**
  - Hand-update both model lock files ([`rattle/logic/linux/table/model.lock`](/rattle/logic/linux/table/model.lock) and [`rattle/compiler/backend/refinement/model/source/model.lock`](/rattle/compiler/backend/refinement/model/source/model.lock)), [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt), and [`rattle/logic/linux/descriptors/src/Table.antt`](/rattle/logic/linux/descriptors/src/Table.antt#L23-L25) (recording `io_uring_setup` as creating a descriptor), then regenerate via `rattle/bootstrap/mounts/generate.sh`, `rattle/logic/linux/generate.sh`, and `rattle/library/std/generate-linux.sh`.
  - Extend the separation-logic ownership rules in `rattle/logic/` so an `io_uring` ring tracks in-flight buffer ownership tokens (returning buffer ownership to the caller only when its matching CQE is reaped after completion or cancellation).
- **Additive `std::os::linux` wrappers (`rattle/library/std/`):**
  - Expose safe, proven `std::os::linux::io_uring` ring setup, SQE submission (enforcing the modeled opcode/argument guard), cancellation, CQE reaping, and clean teardown APIs under `rattle/library/std/src/os/linux/`, ensuring dropping a ring with in-flight operations cancels and reaps all pending operations before freeing buffers.
  - Update [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L521), and [`rattle/library/std/README.md`](/rattle/library/std/README.md) to document `io_uring` support and limits.
- **Verification & bootstrap:**
  - Extend `x86-model/x86-run` (including `x86-run/X86Run/Run/Main.lean:431` and opcode checks in `x86-run/confine.c`)—or run a dedicated Linux 6.18 trace harness—to validate the Lean `x86-user` `io_uring` model against real Linux 6.18 execution on `x86_64-linux`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) so Bazel uses the updated stated logic hash.
  - Re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native x86-64 Linux loopback UDP `io_uring` end-to-end tests proving memory safety and exercising submit/cancel/complete/teardown paths.

## Closes

- https://github.com/kixel-ai/rattle/issues/10

## Related

- [Import #10 (batched UDP), #11 (32-bit proofs), and #12 (crate scaling)](https://github.com/kixel-ai/rattle/pull/14) - covers the batched UDP (`sendmmsg`/`recvmmsg`, modeled in `x86-user`) and `setsockopt` portion of `#10` in `m1`

## Hosts

- linux
- x86_64 - Lean x86-model validation, rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running Linux `io_uring` tests require x86-64 Linux
