# [M] Add read-only NETLINK_ROUTE multicast watcher in std::os::linux::net

## Goal

Expose a strictly read-only `NETLINK_ROUTE` multicast event watcher (e.g. `std::os::linux::net::RouteEvents`) in `library/std` built on PR `#37`'s private `socket_netlink_route`—subscribing to typed `RTMGRP_IPV4_IFADDR`, `RTMGRP_IPV6_IFADDR`, `RTMGRP_IPV4_ROUTE`, and `RTMGRP_IPV6_ROUTE` groups, decoding `RTM_NEW*`/`RTM_DEL*` notifications with bounded buffers and kernel-sender verification, providing readiness waiting without exposing `AsFd`/`RawFd`, and handling `ENOBUFS` overflow via an explicit resync state machine—for event-driven QUIC rebind with zero `rattle/logic/linux/` edits, zero compiler rebuild, and zero new axioms.

Non-goals: editing `rattle/logic/linux/`, `x86-model`, or the compiler (all required syscalls exist once PR `#37` lands), implementing `AsFd`/`AsRawFd`/`IntoRawFd` on the watcher (which would break PR `#37`'s read-only confinement boundary by letting safe callers write `RTM_NEW*`/`RTM_DEL*` mutations via `std::os::linux::sendto`), adding `NETLINK_SOCK_DIAG` (`protocol == 4`) or `RTM_GETQDISC` (owned by [`/quest/m2/netlink-qdisc-and-sock-diag.md`](/quest/m2/netlink-qdisc-and-sock-diag.md)), or exposing raw caller-authored netlink request frames.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#248`): ✅ plan as a pure `library/std` `[M]` `m1` quest sequenced directly after PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) with zero `logic/linux/` or bootstrap changes, strictly preserving PR `#37`'s private-fd confinement boundary (alternatives: folding into PR `#37` rejected as delaying an already-reviewed PR; combining with `#250` rejected as coupling a zero-bootstrap `std` watcher to `#250`'s `logic/linux` + backend refinement wave; exposing `AsFd`/`RawFd` for external `epoll_ctl` rejected as violating PR `#37`'s confinement boundary in `THREAT_MODEL_DETAILS.md` and `DETAILS.md:64`).

- **1. Why zero `logic/linux/` changes are required post-PR `#37`:**
  - PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) adds `pub(crate)` `socket_netlink_route` permitting `(AF_NETLINK, kind % 16 in [SOCK_DGRAM, SOCK_RAW], protocol == 0)`. Because `SOCK_NONBLOCK` (`0x800`) and `SOCK_CLOEXEC` (`0x80000`) are multiples of 16, `SOCK_RAW | SOCK_NONBLOCK | SOCK_CLOEXEC` already passes `is_route_socket`.
  - All four requested legacy multicast groups (`RTMGRP_IPV4_IFADDR`, `RTMGRP_IPV6_IFADDR`, `RTMGRP_IPV4_ROUTE`, `RTMGRP_IPV6_ROUTE`) fit in `sockaddr_nl.nl_groups` (`u32`) passed to already-vetted `bind` ([`Calls.antt:169`](/rattle/logic/linux/calls/src/Calls.antt#L169)), and reading/waiting/buffering use already-vetted `recvmsg` ([`Calls.antt:392`](/rattle/logic/linux/calls/src/Calls.antt#L392)), `poll` ([`Calls.antt:365`](/rattle/logic/linux/calls/src/Calls.antt#L365)), and `setsockopt_rcvbuf` ([`Calls.antt:300`](/rattle/logic/linux/calls/src/Calls.antt#L300)).

- **2. Read-only `RouteEvents` watcher & confinement boundary (`rattle/library/std/src/os/linux/net/`):**
  - Keep the underlying `OwnedFd` strictly private inside `RouteEvents`—**do NOT implement `AsFd`, `AsRawFd`, or `IntoRawFd`**—so safe code cannot pass the netlink fd to `std::os::linux::{sendto, write}` to emit `RTM_NEWLINK`/`RTM_DELROUTE` mutations under `CAP_NET_ADMIN` (preserving [`rattle/compiler/backend/refinement/DETAILS.md:64`](/rattle/compiler/backend/refinement/DETAILS.md#L64) and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md)).
  - Provide typed subscription options (`RouteGroup` bitflags covering `IPV4_IFADDR`, `IPV6_IFADDR`, `IPV4_ROUTE`, `IPV6_ROUTE`, plus optional initial `SO_RCVBUF` sizing applied before `bind` so early multicast bursts are not dropped).
  - Bind `sockaddr_nl { nl_family: AF_NETLINK, nl_pad: 0, nl_pid: 0, nl_groups: groups }` on a `SOCK_RAW | SOCK_NONBLOCK | SOCK_CLOEXEC` socket, closing the fd on any setup error and on `Drop` (plus an explicit `close(self) -> io::Result<()>`).
  - Readiness integration without leaking the fd:
    - Provide `wait(&self, timeout: Option<Duration>) -> io::Result<bool>` backed by `poll` (`POLLIN`).
    - If event-loop integration with `epoll` is needed, provide a confined `register_epoll_read(&self, epoll_fd: BorrowedFd<'_>, token: u64)` / `deregister_epoll(&self, epoll_fd: BorrowedFd<'_>)` helper inside `std::os::linux::net` that registers read-only `EPOLLIN` directly without ever returning the netlink fd to callers.

- **3. Bounded parsing, kernel-sender authentication, and `ENOBUFS` resync (`netlink.rt`, `netlink/message.rt`):**
  - Extend PR `#37`'s netlink message decoder (`netlink/message.rt`) to decode `RTM_NEWADDR`, `RTM_DELADDR`, `RTM_NEWROUTE`, and `RTM_DELROUTE` into typed `RouteEvent` variants alongside PR `#37`'s existing `RTM_NEW*` dump decoders, enforcing strict `nlmsg_len`/`rta_len` bounds and non-zero forward progress on every frame so malformed bytes cannot panic or loop.
  - Read datagrams with already-vetted `recvmsg` ([`Calls.antt:392`](/rattle/logic/linux/calls/src/Calls.antt#L392)) rather than `recvfrom`: because `may_receive` ([`SystemCalls.antt:80`](/rattle/logic/linux/calls/src/SystemCalls.antt#L80)) forbids passing `MSG_TRUNC` as an input flag and `recvfrom` returns no output flags, `recvmsg` is required so the watcher can inspect `msg_flags & MSG_TRUNC != 0` and reliably detect truncation even when a cut falls on a `nlmsghdr` boundary.
  - Validate `is_from_linux(sender)` (`nl_pid == 0` in `msg_name`) on every `recvmsg` datagram (matching PR `#37`'s `netlink.rt` invariant) and discard non-kernel datagrams so unprivileged or sibling processes cannot spoof route/address events.
  - Use a fixed/bounded receive buffer (no unbounded per-packet allocation on hostile or bursty streams).
  - Handle `ENOBUFS` and `msg_flags & MSG_TRUNC` explicitly: when `recvmsg` returns `ENOBUFS` or sets `MSG_TRUNC` in `msg_flags`, latch an explicit `needs_resync` flag and surface `RouteEvent::ResyncRequired` (or `Err`/typed variant) instead of silently dropping events; expose a bounded `resync()` helper that reloads current state via PR `#37`'s read-only `interface_addresses()` and `routes()` dumps and clears the overflow latch.
  - Add tight `Allows.antt` entries ([`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt)) and update `Invariants/Netlink.antt` / `THREAT_MODEL_DETAILS.md` if needed.

- **4. Tests & verification (zero compiler rebuild):**
  - Add proved unit tests for `RTM_NEWADDR`/`RTM_DELADDR`/`RTM_NEWROUTE`/`RTM_DELROUTE` parsing, malformed/truncated `nlmsg`/`rta` rejection, non-zero `nl_pid` sender filtering, and `ENOBUFS` → `needs_resync` → `resync()` state transitions (verifying the latch and recovery deterministically).
  - Add a native Linux integration test opening `RouteEvents` (with `IPV4_IFADDR | IPV4_ROUTE`), verifying non-blocking `try_recv()` returns `None` / `WouldBlock` cleanly, `wait(Some(Duration::ZERO))` returns `Ok(false)`, and `RouteEvents` does not implement `AsFd`/`AsRawFd`.
  - Run `quest test --tier pr` (reuses `main`'s cached `build/rattle` for `library/std`-only changes) and prove `//library/std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules.

## Closes

- [#248](https://github.com/kixel-ai/rattle/issues/248)

## Required

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - PR `#37` introduces `pub(crate)` `socket_netlink_route` and the initial `std::os::linux::net::netlink` dump helpers

## Related

- [Extend read-only AF_NETLINK helpers with RTM_GETQDISC and NETLINK_SOCK_DIAG](/quest/m2/netlink-qdisc-and-sock-diag.md) - sibling netlink extension touching `netlink.rt` and `netlink/message.rt`

## Hosts

- linux
- x86_64 - proves `//library/std` using cached `build/rattle` and runs native Linux `NETLINK_ROUTE` multicast watcher tests
