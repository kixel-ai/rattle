# [M] Extend read-only AF_NETLINK helpers with RTM_GETQDISC and NETLINK_SOCK_DIAG

## Goal

Generalize PR `#37`'s private `is_route_socket` predicate in `rattle/logic/linux/` to admit `NETLINK_SOCK_DIAG` (`protocol == 4`) alongside `NETLINK_ROUTE` (`protocol == 0`)—keeping the netlink socket wrapper strictly `pub(crate)` so safe code can never send `SOCK_DESTROY` or `RTM_NEW*`/`RTM_DEL*` mutations—and expose typed, read-only `qdiscs()` (`RTM_GETQDISC` + `TCA_STATS2` / `fq_codel` `xstats` matched by `TCA_KIND`) and `udp_socket_diagnostics()` (`SOCK_DIAG_BY_FAMILY` + `INET_DIAG_MEMINFO`) snapshot helpers in `std::os::linux::net` using `Option<...>` for kernel-dependent nested TLVs, with zero `x86-model` changes and zero new axioms.

Non-goals: editing `x86-model` (`AF_NETLINK` is already in `socketFamilies` at [`Signature.antt:373`](/x86-model/x86-user/antt/X86User/Linux/External/Signature.antt#L373)), exposing a public `AF_NETLINK` socket constructor or `AsFd`/`RawFd` (which would allow `SOCK_DESTROY` under `CAP_NET_ADMIN`), accepting raw caller-supplied netlink request bytes, or duplicating the `NETLINK_ROUTE` multicast watcher owned by [`/quest/m1/netlink-route-multicast-watcher.md`](/quest/m1/netlink-route-multicast-watcher.md).

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#250`): ✅ plan as an `[M]` `m2` quest sequenced after PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) that generalizes PR `#37`'s private `is_route_socket` to accept `protocol in [0, 4]` rather than adding a second `Sysno.socket` dispatch name, keeping `NETLINK_SOCK_DIAG` strictly `pub(crate)` and separate from `#248`'s zero-bootstrap pure-`std` watcher (alternatives: adding a separate `socket_netlink_sock_diag` entry in `Calls.antt` rejected as complicating `wants_special`/`name_for` dispatch proofs for zero confinement gain when both protocols stay `pub(crate)`; combining with `#248` rejected as dragging `#248` into a `logic/linux` + backend-refinement wave; exposing raw caller-built netlink requests rejected as allowing `SOCK_DESTROY` mutations under `CAP_NET_ADMIN`).

- **1. Generalize PR `#37`'s private `AF_NETLINK` predicate in `rattle/logic/linux/` (zero `x86-model` edits):**
  - `AF_NETLINK` is already admitted in `x86-model` ([`x86-model/x86-user/antt/X86User/Linux/External/Signature.antt:373`](/x86-model/x86-user/antt/X86User/Linux/External/Signature.antt#L373)).
  - While `RTM_GETQDISC` (`38`) runs on `NETLINK_ROUTE` (`protocol == 0`), `NETLINK_SOCK_DIAG` requires `protocol == 4`, which PR `#37`'s `is_route_socket` (`eqb protocol 0`) rejects.
  - Generalize PR `#37`'s private netlink socket entry in [`rattle/logic/linux/calls/src/SystemCalls.antt`](/rattle/logic/linux/calls/src/SystemCalls.antt#L45-L55) and [`rattle/logic/linux/signatures/src/Signatures.antt`](/rattle/logic/linux/signatures/src/Signatures.antt#L42-L46) to allow `any (eqb protocol) [ 0, 4 ]` (`NETLINK_ROUTE` and `NETLINK_SOCK_DIAG`), keeping the single `Sysno.socket` special dispatch and keeping the generated wrapper strictly `pub(crate)` via `if_private` in [`rattle/library/std/generate-linux.sh:307`](/rattle/library/std/generate-linux.sh#L307).
  - Update backend refinement proofs in `rattle/compiler/backend/refinement/linux/` for the widened protocol check, and regenerate `SysCalls.antt`, `runtime/src/calls.rt`, `linux.rt`, and `Wrappers.antt`.
  - Document **both** security-boundary trade-offs of `NETLINK_SOCK_DIAG` (`protocol == 4`) accurately in [`rattle/logic/linux/calls/src/SystemCalls.antt:48`](/rattle/logic/linux/calls/src/SystemCalls.antt#L48), [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt), [`rattle/compiler/backend/refinement/DETAILS.md:64`](/rattle/compiler/backend/refinement/DETAILS.md#L64), and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md):
    1. **`SOCK_DESTROY` confinement:** `NETLINK_SOCK_DIAG` supports `SOCK_DESTROY` under `CAP_NET_ADMIN`, so `std` never hands out the descriptor and only issues read-only `SOCK_DIAG_BY_FAMILY` / `RTM_GETQDISC` dump requests.
    2. **Kernel module auto-loading (`request_module`):** Unlike `RTM_GETQDISC` (which reuses PR `#37`'s `NETLINK_ROUTE`), sending `SOCK_DIAG_BY_FAMILY` on `NETLINK_SOCK_DIAG` can trigger Linux's unprivileged `request_module` (`inet_diag` / `udp_diag` / `net-pf-16-proto-4-type-2`) when those handlers are built as loadable modules—an exception to `SystemCalls.antt:48`'s general module-loader prohibition. Explicitly accept and document this narrow exception (noting operators who prohibit module auto-loading disable it via `kernel.modules_disabled=1` or seccomp, in which case `udp_socket_diagnostics()` returns `ENOENT`/`EPROTONOSUPPORT`).

- **2. Read-only `qdiscs()` snapshot (`RTM_GETQDISC` + `TCA_STATS2` / `fq_codel` `xstats`):**
  - Extend `rattle/library/std/src/os/linux/net/netlink.rt` and `netlink/message.rt` with a one-shot `qdiscs() -> io::Result<Vec<QdiscStats>>` dump issuing `RTM_GETQDISC` (`NLM_F_REQUEST | NLM_F_DUMP`), verifying `is_from_linux(sender)` (`nl_pid == 0`) on every reply, and closing the private socket before returning.
  - Decode `tcmsg` (`tcm_ifindex`, `tcm_handle`, `tcm_parent`) and top-level/nested TLVs (`TCA_KIND`, `TCA_STATS2` → `TCA_STATS_BASIC`/`TCA_STATS_QUEUE`, and `TCA_XSTATS`) with strict `nla_len >= 4`, alignment, and non-zero-progress guards so malformed or truncated nested TLVs never panic or loop infinitely.
  - Match `TCA_KIND` explicitly (e.g., `"fq_codel"`) before decoding `TCA_XSTATS` into `Option<FqCodelXstats>`, returning `None` for other qdisc kinds (`"noqueue"`, `"pfifo_fast"`, `"mq"`, etc.) and using `Option<...>` for every optional nested stat so absent attributes are never conflated with `0`.

- **3. Read-only `udp_socket_diagnostics()` snapshot (`NETLINK_SOCK_DIAG` + `INET_DIAG_MEMINFO`):**
  - Add a one-shot `udp_socket_diagnostics() -> io::Result<Vec<UdpSocketDiag>>` (supporting IPv4 and IPv6 `AF_INET`/`AF_INET6` `IPPROTO_UDP` `SOCK_DIAG_BY_FAMILY` dumps with `INET_DIAG_MEMINFO` requested in `idiag_ext`), verifying `nl_pid == 0` on every datagram and closing the private socket before returning.
  - Decode `inet_diag_msg` (local/remote address & port, state, inode, rqueue/wqueue) and optional nested `INET_DIAG_MEMINFO` (`rmem_alloc`, `rcvbuf`, `wmem_alloc`, `sndbuf`, `fwd_alloc`, `wmem_queued`, `optmem`, `backlog`, `drops`) into `Option<SocketMemInfo>`, preserving `None` when the kernel omits the attribute.
  - Handle missing or disabled kernel modules (`CONFIG_INET_UDP_DIAG` absent, unloaded with `kernel.modules_disabled=1`, or blocked by seccomp: `ENOENT`/`EPROTONOSUPPORT`/`EPERM`) cleanly as `Err(io::Error)` rather than panicking.
  - Add tight `Allows.antt` entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt).

- **4. Tests & verification:**
  - Add proved parser unit tests covering: valid `RTM_GETQDISC` frames with `"fq_codel"` `xstats` vs `"noqueue"` (confirming `xstats` is `None`), missing `TCA_STATS2` attributes (`None` vs `0`), valid `SOCK_DIAG_BY_FAMILY` IPv4/IPv6 UDP frames with and without `INET_DIAG_MEMINFO`, and malformed/zero-length/overlapping nested TLVs.
  - Add native Linux integration tests calling `qdiscs()` (verifying non-empty loopback/interface qdiscs without panicking) and `udp_socket_diagnostics()` against a locally bound `UdpSocket` (accepting `ENOENT`/`EPROTONOSUPPORT` cleanly if `inet_udp_diag` is not loaded in the test kernel).
  - Run `quest test --tier pr` and `quest test --tier gate` (building 1-stage `build/rattle-dev` and proving `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules).

## Closes

- [#250](https://github.com/kixel-ai/rattle/issues/250)

## Required

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - PR `#37` introduces `socket_netlink_route`, `is_route_socket`, and `std::os::linux::net::netlink`

## Related

- [Add read-only NETLINK_ROUTE multicast watcher in std::os::linux::net](/quest/m1/netlink-route-multicast-watcher.md) - sibling netlink quest modifying `netlink.rt` and `netlink/message.rt`

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev`, proves `logic/linux` + `//library/std` + `//compiler:proved` + `//compiler:verdicts`, and runs native netlink diagnostic tests
