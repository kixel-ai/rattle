# [S] Model and expose Linux SO_ATTACH_REUSEPORT_CBPF for QUIC shard steering

## Goal

Add the single missing `SO_ATTACH_REUSEPORT_CBPF` (`sock_fprog`) socket-option row to `x86-model/x86-user` (Lean and AnTT), regenerate `rattle/logic/linux` and `std`, and expose a proven `std::os::linux::net` wrapper so `moq`/`kuic-sock` can steer QUIC connection IDs across `SO_REUSEPORT` worker sockets in pure Rattle with zero axioms.

Non-goals: adding eBPF (`SO_ATTACH_REUSEPORT_EBPF` / `bpf()` syscall) or modifying other `setsockopt` options (owned by [`/quest/m1/linux-udp-offload-sockopts.md`](/quest/m1/linux-udp-offload-sockopts.md) and [`/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ add this 1-row `x86-user` extension in `m1` because `SO_ATTACH_REUSEPORT_CBPF` shares the exact `sock_fprog` ABI already modeled for `SO_ATTACH_FILTER` and directly unblocks multi-worker QUIC sharding (`kuic-sock`).

- **`x86-model/x86-user` 1-row addition (Lean + AnTT):**
  - Mirror the existing `SO_ATTACH_FILTER` `sock_fprog` row at [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:656-657`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L656-L657) (`locking setsockopt zero [ socketFd, const SOL_SOCKET, const SO_ATTACH_REUSEPORT_CBPF, perhaps (inArray (items 5 8)), const 16, long ]`) in both `x86-model/x86-user/lean/` and `Rows.antt` (`SO_ATTACH_REUSEPORT_CBPF` is already imported on line 66 and excluded from plain `socketOptions` on line 668).
  - Verify the Lean `x86-user` model builds cleanly and matches Linux 6.18 `SO_ATTACH_REUSEPORT_CBPF` behavior in `x86-run` / trace validation.
- **Rattle logic, model locks & `std` wrapper (`rattle/logic/linux/`, `rattle/library/std/`):**
  - Update both model lock files ([`rattle/logic/linux/table/model.lock`](/rattle/logic/linux/table/model.lock) and [`rattle/compiler/backend/refinement/model/source/model.lock`](/rattle/compiler/backend/refinement/model/source/model.lock)) and admit `SO_ATTACH_REUSEPORT_CBPF` in [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt) / [`rattle/logic/linux/calls/src/SystemCalls.antt`](/rattle/logic/linux/calls/src/SystemCalls.antt), enforcing valid non-empty `sock_filter` slice bounds (`len <= BPF_MAXINSNS`).
  - Regenerate via `rattle/bootstrap/mounts/generate.sh`, `rattle/logic/linux/generate.sh`, and `rattle/library/std/generate-linux.sh`, and expose a safe typed `attach_reuseport_cbpf` wrapper in `rattle/library/std/src/os/linux/net.rt`.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Re-prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add a native `x86_64-linux` loopback UDP test creating two `SO_REUSEPORT` sockets, attaching a deterministic cBPF steering program via `attach_reuseport_cbpf`, and verifying packets route to the selected socket.

## Related

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - sibling `m1` Linux networking quest

## Hosts

- linux
- x86_64 - Lean `x86-user` build, rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running native Linux cBPF tests require x86-64 Linux
