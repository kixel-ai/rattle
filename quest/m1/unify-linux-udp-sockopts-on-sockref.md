# [S] Move PR #24 Linux UDP/IP sockopts onto os::linux::net::SockRef and standardize bool getsockopt decoding

## Goal

Unify Rattle's Linux-only socket option APIs on `std::os::linux::net::SockRef` (introduced by [PR `#37`](https://github.com/kixel-ai/rattle/pull/37), zero compiler or logic changes, zero new axioms): remove the 10 Linux-only methods added to cross-platform [`UdpSocket`](/rattle/library/third_party/rust/std/src/net/udp.rt#L197-L276) and [`Socket`](/rattle/library/third_party/rust/std/src/net/socket/options.rt#L148-L231) by [PR `#24`](https://github.com/kixel-ai/rattle/pull/24) (`udp_segment`, `udp_gro`, `ip_recvtos`, `ip_pktinfo`, `ip_mtu_discover`, and their setters), expose them on `std::os::linux::net::SockRef<'a>` using PR `#37`'s naming and typed `MtuDiscovery` enum, and standardize all 7 boolean `getsockopt` decoders in `options.rt` onto PR `#37`'s 4-byte `u32` decoder.

Non-goals: keeping deprecated alias methods on `UdpSocket` (clean break before external callers pin them, per [`VISION.md`](/VISION.md)), modifying `rattle/logic/linux/` or `rattle/library/std/src/os/linux.rt` (the underlying proven syscall wrappers stay unchanged), adding a `size >= 4` check to `getsockopt` (matching PR `#37`'s 12 options; the 128-byte buffer starts zeroed), or refactoring `Wrappers.antt`.

## Plan

Decided 2027-01-02 (orchestrator, `/quest-plan` 2027-01-02 audit, superseding PR `#24`'s earlier orchestrator note): ✅ cleanly move PR `#24`'s 10 Linux-only socket-option methods off cross-platform `std::net::UdpSocket` onto the `std::os::linux::net::SockRef<'a>` (borrowing any `AsFd`) + typed `MtuDiscovery` API approved by the maintainer in [PR `#37`](https://github.com/kixel-ai/rattle/pull/37) (`## Decisions`: *"Maintainer: Keep SockRef<'a> borrowing any AsFd (rattle/library/std/src/os/linux/net/options.rt:80), matching socket2 so one set of Linux socket-option methods serves UdpSocket, TcpStream, and TcpListener"*) so IPv4 and IPv6 Linux socket options share one uniform, non-fragmented API and `std::net::UdpSocket` remains portable for `#252` (macOS/Windows). If PR `#37` lands with a different type or enum name, target whatever `std::os::linux::net` socket-options wrapper and MTU-discovery enum PR `#37` lands (rejected: keeping both `UdpSocket` and `SockRef` APIs; adding compatibility aliases on `UdpSocket`; folding into already-approved open PR `#37`).

- **Remove the 10 Linux-only methods from `UdpSocket` and `Socket`:**
  - Delete `udp_segment`, `set_udp_segment`, `udp_gro`, `set_udp_gro`, `ip_recvtos`, `set_ip_recvtos`, `ip_pktinfo`, `set_ip_pktinfo`, `ip_mtu_discover`, and `set_ip_mtu_discover` from [`rattle/library/third_party/rust/std/src/net/udp.rt`](/rattle/library/third_party/rust/std/src/net/udp.rt#L197-L276) and [`rattle/library/third_party/rust/std/src/net/socket/options.rt`](/rattle/library/third_party/rust/std/src/net/socket/options.rt#L148-L231), plus their 20 `Allows.antt` entries under `net::socket::options::impl-Socket::*` and `net::udp::impl-UdpSocket::*` in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt#L571-L672). (Verified: zero in-repo callers outside `rattle/tests/library/net/options.rt`.)
- **Expose all 10 methods on `std::os::linux::net::SockRef<'a>` (introduced by PR `#37`):**
  - Follow PR `#37`'s naming and typed-enum conventions on `SockRef<'a>` (so any `AsFd` socket—`UdpSocket`, `TcpStream`, `TcpListener`, `OwnedFd`—can use them):
    - `udp_segment(&self) -> io::Result<u32>` / `set_udp_segment(&self, segment: u32) -> io::Result<()>`
    - `udp_gro(&self) -> io::Result<bool>` / `set_udp_gro(&self, is_on: bool) -> io::Result<()>`
    - `recv_tos_v4(&self) -> io::Result<bool>` / `set_recv_tos_v4(&self, is_on: bool) -> io::Result<()>`
    - `recv_pktinfo_v4(&self) -> io::Result<bool>` / `set_recv_pktinfo_v4(&self, is_on: bool) -> io::Result<()>`
    - `mtu_discover_v4(&self) -> io::Result<MtuDiscovery>` / `set_mtu_discover_v4(&self, mode: MtuDiscovery) -> io::Result<()>`
  - Add the corresponding `calls_named` entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) under `os::linux::net::options::impl-SockRef::*` (matching PR `#37`).
- **Standardize 4-byte `u32` boolean `getsockopt` decoding:**
  - Replace `Ok(value[0] != 0)` in [`rattle/library/third_party/rust/std/src/net/socket/options.rt`](/rattle/library/third_party/rust/std/src/net/socket/options.rt#L70) (`nodelay`, `broadcast`, `multicast_loop_v4`, `multicast_loop_v6`) and the moved `SockRef` getters (`udp_gro`, `recv_tos_v4`, `recv_pktinfo_v4`) with the shared 4-byte little-endian `u32::from_le_bytes(...) != 0` (`number() != 0`) decoder from PR `#37` for consistency across all Linux `c_int` socket options.
- **Update tests & verify:**
  - Migrate `udp_offload()` in [`rattle/tests/library/net/options.rt`](/rattle/tests/library/net/options.rt#L25-L56) (or move it into PR `#37`'s `linux_options.rt`) to call `SockRef::from(&sender)` / `SockRef::from(&receiver)` with `MtuDiscovery`, verifying both loopback GSO/GRO/TOS/PKTINFO/MTU tests and `//tests/programs/linux/options:options_test`.
  - Run `quest test --tier pr` and `quest test --tier gate` (`//library/std`, `//tests/library/net/...`) with zero compiler rebuild and zero new axioms.

## Required

- [Expose Linux QUIC/TCP socket options, CPU affinity, and netlink route dumps in std](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - introduces `std::os::linux::net::SockRef<'a>` and `MtuDiscovery` (PR `#37`)

## Related

- [#252](https://github.com/kixel-ai/rattle/issues/252) - macOS and Windows UDP metadata/offload primitives benefit from keeping `std::net::UdpSocket` cross-platform
- [Replace raw-u32 fd APIs with BorrowedFd, type os::linux buffers, and separate LoggedFile](/quest/m4/typed-fd-apis-and-linear-logged-files.md) - sibling `os::linux` fd-typing quest

## Hosts

- linux
- x86_64 - proves `//library/std` and runs loopback `//tests/library/net/...` tests
