# [S] Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK

## Goal

Expose proven, additive `std::os::linux` / `std::net` wrappers for Linux networking and thread-pinning syscalls that are already modeled in `x86-model/x86-user`—completing dual-stack QUIC/TCP relay metadata (`IPV6_RECVTCLASS`, `IPV6_RECVPKTINFO`, `IPV6_MTU_DISCOVER`, `IPV6_DONTFRAG`, `IPV6_RECVERR`, `IP_RECVERR`, `SO_TIMESTAMPNS`, `SO_NO_CHECK`, `SO_ACCEPTCONN`, `SO_BUSY_POLL`, `SO_INCOMING_CPU`, `TCP_NOTSENT_LOWAT`), worker-thread CPU affinity (`sched_setaffinity`), and typed read-only `AF_NETLINK` `NETLINK_ROUTE` (`RTM_GET*`) dump helpers for interface/route discovery (keeping the raw netlink descriptor private)—without touching `x86-model` or adding axioms.

Non-goals: duplicating the IPv4 UDP offload options (`UDP_SEGMENT`, `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER`) owned by [`/quest/m1/linux-udp-offload-sockopts.md`](/quest/m1/linux-udp-offload-sockopts.md), adding `SO_ATTACH_REUSEPORT_CBPF` (owned by [`/quest/m1/linux-reuseport-cbpf.md`](/quest/m1/linux-reuseport-cbpf.md)), or exposing raw `AF_NETLINK` descriptors that could send `RTM_NEW*`/`RTM_DEL*` requests or trigger kernel module auto-loading under `CAP_NET_ADMIN`.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ expose these already-modeled Linux syscalls immediately in `m1` to unblock `moq` / `kuic-sock` / `native-quic-relay` dual-stack QUIC, TCP backpressure, and thread pinning with minimal proof cost.

- **Plain `setsockopt`/`getsockopt` options (`rattle/logic/linux/`, `rattle/library/std/`):**
  - All 12 options are already covered by `socketOptions` in [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L665-L675):
    - `SOL_IPV6`: `IPV6_RECVTCLASS`, `IPV6_RECVPKTINFO`, `IPV6_MTU_DISCOVER`, `IPV6_DONTFRAG`, `IPV6_RECVERR`.
    - `SOL_IP`: `IP_RECVERR`.
    - `SOL_SOCKET`: `SO_TIMESTAMPNS`, `SO_NO_CHECK`, `SO_ACCEPTCONN`, `SO_BUSY_POLL`, `SO_INCOMING_CPU`.
    - `SOL_TCP`: `TCP_NOTSENT_LOWAT`.
  - Admit them in [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt) and [`rattle/logic/linux/calls/src/SystemCalls.antt`](/rattle/logic/linux/calls/src/SystemCalls.antt), regenerate via `rattle/logic/linux/generate.sh` and `rattle/library/std/generate-linux.sh`, and add proven typed wrappers under `rattle/library/std/src/net/socket/options.rt` / `rattle/library/std/src/os/linux/net.rt`.
- **CPU pinning (`sched_setaffinity`, [`Rows.antt:945`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L945)):**
  - `sched_setaffinity` is currently excluded in [`Calls.antt:573`](/rattle/logic/linux/calls/src/Calls.antt#L573) solely because starving sibling threads could affect termination; it never violates memory safety.
  - Audit `rattle/compiler/backend/refinement/linux/` to confirm liveness assumptions hold when `sched_setaffinity` is strictly `#[partial] #[unconfined]` (never usable in `#[total]` proofs) and restricted to `pid == 0` (calling thread) with a non-empty CPU mask; admit it in `Calls.antt` and expose a safe `std::os::linux` wrapper.
- **Interface & route discovery (`AF_NETLINK` `NETLINK_ROUTE` typed `RTM_GET*` helpers):**
  - `AF_NETLINK` is already in `socketFamilies` ([`x86-model/x86-user/antt/X86User/Linux/External/Signature.antt:373`](/x86-model/x86-user/antt/X86User/Linux/External/Signature.antt#L373)) and `SOL_NETLINK` is already in `socketOptions`, filtered out only by `is_family` / `is_plain_socket` in [`SystemCalls.antt:44-52`](/rattle/logic/linux/calls/src/SystemCalls.antt#L44-L52).
  - Note that a raw `NETLINK_ROUTE` socket is **not** read-only: a process with `CAP_NET_ADMIN` can send `RTM_NEWLINK`/`RTM_DEL*` requests that mutate devices/routes or trigger kernel link-module auto-loading (violating [`SystemCalls.antt:46`](/rattle/logic/linux/calls/src/SystemCalls.antt#L46) and [`rattle/compiler/backend/refinement/DETAILS.md`](/rattle/compiler/backend/refinement/DETAILS.md): *"Nor does it set up, change or remove devices through a socket"*).
  - Crucially, do **not** relax `may_pass "socket"` for the public generated `std::os::linux::socket` wrapper (`rattle/library/std/src/os/linux.rt:2357`). Instead, add a dedicated syscall table entry (e.g. `socket_netlink_route`, restricted to `(AF_NETLINK, SOCK_RAW | SOCK_DGRAM, 0 /* NETLINK_ROUTE */)`) marked `pub(crate)` via `if_private` in [`rattle/library/std/generate-linux.sh:307`](/rattle/library/std/generate-linux.sh#L307) (matching `rt_sigprocmask_block`), so `std` never hands out the netlink descriptor and only typed read-only `RTM_GET*` dump helpers (`RTM_GETLINK`, `RTM_GETADDR`, `RTM_GETROUTE`) are exposed under `rattle/library/std/src/os/linux/net.rt`. Record this boundary accurately in [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt) and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) (stating that `std` never hands out the descriptor, rather than claiming another thread cannot guess a raw fd number via `std::os::linux::sendto`).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Re-prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native `x86_64-linux` integration tests exercising the new IPv6/TCP/socket options, `sched_setaffinity(0, ...)`, and opening/querying a `NETLINK_ROUTE` socket.

## Related

- [Add proven Linux UDP offload and metadata `setsockopt` wrappers](/quest/m1/linux-udp-offload-sockopts.md) - sibling `m1` quest covering `UDP_SEGMENT`, `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER` (`PR #24`)
- [Model and expose Linux SO_ATTACH_REUSEPORT_CBPF for QUIC shard steering](/quest/m1/linux-reuseport-cbpf.md) - sibling `m1` quest for the one `x86-user` `setsockopt` row missing for `kuic-sock`

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running native Linux socket/affinity tests require x86-64 Linux
