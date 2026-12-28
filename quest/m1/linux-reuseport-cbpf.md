# [L] Model and expose Linux SO_ATTACH_REUSEPORT_CBPF for QUIC shard steering

## Goal

Model `SO_ATTACH_REUSEPORT_CBPF` (`sock_fprog`) end-to-end in `x86-model/x86-user` (Lean and AnTT `attachFilter` dispatch + external row + `x86-run` confinement/validation), add the hand-written `sock_fprog` header signature, host rules, and backend refinement lemma in `rattle/logic/linux` and `rattle/compiler/backend/refinement/linux`, and expose a proven `std::os::linux` wrapper so `moq`/`kuic-sock` can steer QUIC connection IDs across `SO_REUSEPORT` worker sockets in pure Rattle with zero axioms.

Non-goals: adding eBPF (`SO_ATTACH_REUSEPORT_EBPF` / `bpf()` syscall) or modifying other `setsockopt` options (owned by [`/quest/m1/linux-udp-offload-sockopts.md`](/quest/m1/linux-udp-offload-sockopts.md) and [`/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ model and expose `SO_ATTACH_REUSEPORT_CBPF` in `m1` because it shares the `sock_fprog` header/filter ABI already modeled for `SO_ATTACH_FILTER` and directly unblocks multi-worker QUIC sharding (`kuic-sock`).

- **`x86-model/x86-user` Lean, AnTT & `x86-run` modeling:**
  - Mirror the existing `SO_ATTACH_FILTER` row at [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:656-657`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L656-L657) in both `x86-model/x86-user/lean/` and `Rows.antt` (`SO_ATTACH_REUSEPORT_CBPF` is already imported on line 66 and excluded from plain `socketOptions` on line 668).
  - Add the matching `attachFilter` syscall dispatch in [`x86-model/x86-user/lean/X86User/Linux/Syscalls.lean:170`](/x86-model/x86-user/lean/X86User/Linux/Syscalls.lean#L170) and [`x86-model/x86-user/antt/X86User/Linux/Syscalls.antt:241`](/x86-model/x86-user/antt/X86User/Linux/Syscalls.antt#L241) so `setsockopt(..., SOL_SOCKET, SO_ATTACH_REUSEPORT_CBPF, ...)` reads the 16-byte `sock_fprog` header and rewrites the arguments to the filter instruction array exactly like `SO_ATTACH_FILTER`.
  - Update [`x86-model/x86-run/confine.c:552`](/x86-model/x86-run/confine.c#L552) (removing `SO_ATTACH_REUSEPORT_CBPF` from the `-EPERM` `port_filters` rejection list at line 726 and rebuilding/validating its `sock_fprog` header alongside `SO_ATTACH_FILTER`), and update [`x86-model/x86-user/docs/COVERAGE.md:35`](/x86-model/x86-user/docs/COVERAGE.md#L35).
  - Verify the Lean `x86-user` model builds cleanly and passes `x86-run` trace validation against real Linux 6.18 `SO_ATTACH_REUSEPORT_CBPF` execution.
- **Hand-written `sock_fprog` header logic, refinement & `std` wrapper (`rattle/logic/linux/`, `rattle/compiler/backend/refinement/linux/`, `rattle/library/std/`):**
  - Because `by_its_row` in [`rattle/logic/linux/calls/src/SystemCalls.antt`](/rattle/logic/linux/calls/src/SystemCalls.antt) cannot generate a call whose 4th Linux argument is a pointer to a 16-byte `sock_fprog` header (`len`, `filter` pointer) while the model row's 4th argument is the instruction array and 6th is its count, follow the exact hand-written pattern used for `getxattrat`/`setxattrat`:
    - Update both model lock files ([`rattle/logic/linux/table/model.lock`](/rattle/logic/linux/table/model.lock) and [`rattle/compiler/backend/refinement/model/source/model.lock`](/rattle/compiler/backend/refinement/model/source/model.lock)) and regenerate the model mounts via `rattle/bootstrap/mounts/generate.sh`.
    - Add a hand-written filter-header signature (mirroring `takes_attribute` in `rattle/logic/linux/signatures/`), call/host modules mirroring [`rattle/logic/linux/calls/src/Attributes.antt`](/rattle/logic/linux/calls/src/Attributes.antt) and [`rattle/logic/linux/host/src/Attributes.antt`](/rattle/logic/linux/host/src/Attributes.antt), and the matching backend refinement lemma in `rattle/compiler/backend/refinement/linux/` connecting the 16-byte `sock_fprog` struct in memory to `attachFilter`, enforcing non-empty `sock_filter` slice bounds (`len <= BPF_MAXINSNS`).
    - Add the hand-written `setsockopt` `sock_fprog` wrapper in [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt) (above the `generate-linux.sh` region, matching `getxattrat`/`setxattrat`) and expose a safe typed `attach_reuseport_cbpf` API in `rattle/library/std/src/os/linux/net.rt`.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Re-prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add a native `x86_64-linux` loopback UDP test creating two `SO_REUSEPORT` sockets, attaching a deterministic cBPF steering program via `attach_reuseport_cbpf`, and verifying packets route to the selected socket.

## Related

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - sibling `m1` Linux networking quest

## Hosts

- linux
- x86_64 - Lean `x86-user` build, rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running native Linux cBPF tests require x86-64 Linux
