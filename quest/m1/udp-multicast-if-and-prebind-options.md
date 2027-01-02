# [M] Admit IP_MULTICAST_IF/IPV6_MULTICAST_IF and add pre-bind options on std::net::UdpSocket

## Goal

Admit `{set,get}sockopt_{ip,ipv6}_multicast_if` in `rattle/logic/linux/` and `std::os::linux` (already modeled in `x86-model` at [`Rows.antt:671-674`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L671-L674), zero `x86-model` edits), and expose a safe cross-platform pre-bind `UdpSocket` configuration API (`UdpBindOptions` / `UdpSocket::bind_with_options` for `SO_REUSEADDR`, `SO_REUSEPORT`, `SO_RCVBUF`, and `SO_SNDBUF`) plus `set_multicast_if_v4`/`multicast_if_v4` (`&Ipv4Addr` / `Ipv4Addr`, 4-byte `in_addr`), `set_multicast_if_v6`/`multicast_if_v6` (`u32` interface index), and `{set_,}{recv,send}_buffer_size` accessors on `std::net::UdpSocket`—keeping `Socket` option helpers `pub(crate)` and adding zero new axioms.

Non-goals: editing `x86-model` (`IP_MULTICAST_IF = 32 <= IP_PROTOCOL = 52` and `IPV6_MULTICAST_IF = 17 <= SO_ORIGINAL_DST = 80` are already covered by [`Rows.antt:671-674`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L671-L674) and [`Commands.antt:1159-1160,1174-1175`](/x86-model/x86-user/antt/X86User/Abi/Commands.antt#L1159-L1175)), exposing an unbound public `Socket` handle or `pub` helpers on `net::socket::options` (which triggers `#262`'s `AreExportedBy` issue), moving Linux-only UDP offload options off `SockRef` (owned by [PR `#263`](https://github.com/kixel-ai/rattle/pull/263)), or implementing downstream `rattle2`/`snek` hosted shims (`#252`).

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#255`): ✅ plan as an `[M]` `m1` quest sequenced after PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) to avoid 7-file generated-syscall merge collisions and inherit PR `#37`'s backend row-limit bump, combining the 4 `IP{,V6}_MULTICAST_IF` rows with a clean cross-platform pre-bind `UdpBindOptions` API and 4-byte `in_addr` / `u32` interface-index accessors on `std::net::UdpSocket` (alternatives: direct inline fix rejected due to hard collision with ready-to-merge PR `#37` across `Calls.antt`, `Rows.antt`, `SysCalls.antt`, `calls.rt`, `linux.rt`, `Wrappers.antt`, and `Table.antt`; putting these options on Linux-only `SockRef` rejected because `SO_REUSEADDR`/`SO_REUSEPORT` must be applied *before* `bind()` and all 6 options are cross-platform POSIX; post-bind setters only rejected because shared multicast discovery ports fail with `EADDRINUSE` on the second node).

- **1. Admit `{set,get}sockopt_{ip,ipv6}_multicast_if` in `rattle/logic/linux/` (zero `x86-model` edits):**
  - `SOL_IP` / `IP_MULTICAST_IF` (`32`, 4-byte `in_addr`) and `SOL_IPV6` / `IPV6_MULTICAST_IF` (`17`, 4-byte `u32` interface index) are already within `socketOptions` in [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:671-674`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L671-L674).
  - Add `setsockopt_ip_multicast_if`, `getsockopt_ip_multicast_if`, `setsockopt_ipv6_multicast_if`, and `getsockopt_ipv6_multicast_if` to [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt#L310-L367) and [`rattle/logic/linux/signatures/src/Signatures.antt`](/rattle/logic/linux/signatures/src/Signatures.antt#L120-L135) (`has_room 3` for the two `getsockopt_*` entries, matching `getsockopt_ip_multicast_ttl` and `getsockopt_ipv6_multicast_hops`).
  - Regenerate [`rattle/logic/guarantees/src/SysCalls.antt`](/rattle/logic/guarantees/src/SysCalls.antt), [`rattle/compiler/backend/runtime/src/calls.rt`](/rattle/compiler/backend/runtime/src/calls.rt), [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt), and `Wrappers.antt` via [`rattle/logic/linux/generate.sh`](/rattle/logic/linux/generate.sh) and [`rattle/library/std/generate-linux.sh`](/rattle/library/std/generate-linux.sh).
  - Note `{set,get}sockopt_reuseaddr`, `{set,get}sockopt_reuseport`, `{set,get}sockopt_rcvbuf`, and `{set,get}sockopt_sndbuf` are **already** vetted and generated on `main` ([`Calls.antt:279-367`](/rattle/logic/linux/calls/src/Calls.antt#L279-L367), [`linux.rt:4436-4476,5175-5241`](/rattle/library/std/src/os/linux.rt#L4436-L4476)).

- **2. Expose pre-bind `UdpBindOptions` and multicast/buffer accessors on `std::net::UdpSocket`:**
  - Actual `std::net` source paths are [`rattle/library/third_party/rust/std/src/net/udp.rt`](/rattle/library/third_party/rust/std/src/net/udp.rt#L21-L39) and [`rattle/library/third_party/rust/std/src/net/socket/options.rt`](/rattle/library/third_party/rust/std/src/net/socket/options.rt#L15-L42).
  - Keep all low-level helpers on `Socket` in `net/socket/options.rt` strictly `pub(crate)` (matching `nodelay`, `ttl`, `broadcast` and avoiding `#262`'s `AreExportedBy` issue on private types), and reuse the 4-byte `u32` option decoder standardized in [PR `#263`](https://github.com/kixel-ai/rattle/pull/263).
  - Add a value-type `pub struct UdpBindOptions` (with `new()` / `Default` and fluent setters `reuse_address(bool)`, `reuse_port(bool)`, `recv_buffer_size(usize)`, `send_buffer_size(usize)`) and `UdpSocket::bind_with_options<A: ToSocketAddrs>(addresses: A, options: &UdpBindOptions) -> io::Result<UdpSocket>`:
    - In `bind_to_with_options`, create `Socket::new(family(address), Kind::Datagrams)?`, apply configured pre-bind options (`SO_REUSEADDR`, `SO_REUSEPORT`, `SO_RCVBUF`, `SO_SNDBUF`, validating non-zero/fit-in-`i32` buffer sizes cleanly with `InvalidInput` rather than truncating), and then call `socket.bind(...)`, closing the socket on any error.
    - Keep `UdpSocket::bind(addresses)` unchanged as the zero-option default path.
    - Document cross-platform semantics clearly for `#252` (e.g., `SO_REUSEPORT` is POSIX/Linux/macOS/BSD and absent on Windows where `SO_REUSEADDR` shares multicast ports).
  - Add typed `UdpSocket` accessors:
    - `set_multicast_if_v4(&self, interface: &Ipv4Addr) -> io::Result<()>` and `multicast_if_v4(&self) -> io::Result<Ipv4Addr>` using the portable 4-byte `struct in_addr` representation (`interface.octets()` — never Linux-only 12-byte `ip_mreqn` — so `setsockopt` and `getsockopt` share one cross-platform wire format).
    - `set_multicast_if_v6(&self, interface: u32) -> io::Result<()>` and `multicast_if_v6(&self) -> io::Result<u32>` matching `join_multicast_v6`'s `interface: u32` convention ([`udp.rt:338-340`](/rattle/library/third_party/rust/std/src/net/udp.rt#L338-L340)).
    - `set_recv_buffer_size(&self, size: usize) -> io::Result<()>`, `recv_buffer_size(&self) -> io::Result<usize>`, `set_send_buffer_size(&self, size: usize) -> io::Result<()>`, and `send_buffer_size(&self) -> io::Result<usize>`, documenting Linux's kernel doubling on readback and silent clamping to `net.core.{r,w}mem_max`.
  - Add exact `calls_named` / `only_calls_named` / `fallible_calls_named` entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt#L552-L672) (coordinating adjacent lines with [PR `#263`](https://github.com/kixel-ai/rattle/pull/263)).

- **3. Tests & verification:**
  - Add native Linux loopback tests exercising:
    - Two `UdpSocket`s bound to the same IPv4/IPv6 port with `UdpBindOptions::new().reuse_address(true).reuse_port(true)` succeeding without `EADDRINUSE`.
    - `set_multicast_if_v4(&Ipv4Addr::LOCALHOST)` / `multicast_if_v4()` round-trip and `set_multicast_if_v6(0)` / `multicast_if_v6()` round-trip.
    - `recv_buffer_size` / `send_buffer_size` pre-bind and post-bind setters and readback (checking `>= requested` or `> 0` rather than exact equality because Linux doubles and clamps to `rmem_max`/`wmem_max`), plus rejecting out-of-range/zero buffer sizes cleanly with `InvalidInput`.
  - Run `quest test --tier pr` and `quest test --tier gate` (building 1-stage `build/rattle-dev` and proving `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or `unproved` modules).

## Closes

- [#255](https://github.com/kixel-ai/rattle/issues/255)

## Required

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - PR `#37` modifies `Calls.antt`, `Rows.antt`, `SysCalls.antt`, `runtime/src/calls.rt`, `linux.rt`, `Wrappers.antt`, and `Table.antt` and bumps the backend row limit to 360

## Related

- [PR `#263` (`unify-linux-udp-sockopts-on-sockref`)](https://github.com/kixel-ai/rattle/pull/263) - sibling `m1` UDP sockopt quest touching `udp.rt`, `socket/options.rt`, and `Allows.antt`
- [#252](https://github.com/kixel-ai/rattle/issues/252) - cross-platform `std::net` hosted portability tracking
- [#262](https://github.com/kixel-ai/rattle/issues/262) - keep `Socket` option helpers `pub(crate)` rather than `pub`

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev`, proves `logic/linux` + `//library/std` + `//compiler:proved` + `//compiler:verdicts`, and runs native UDP multicast/pre-bind tests
