# [S] Add proven Linux UDP offload and metadata setsockopt wrappers

## Goal

Expose proven, additive `setsockopt` / `getsockopt` wrappers in `std::net` / `std::os::linux` for the QUIC UDP offload and metadata options requested in [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10)—`UDP_SEGMENT` (GSO), `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, and `IP_MTU_DISCOVER`—which are already plain `setsockopt` rows in [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L670-L696) and flow directly through `rattle/logic/linux/generate.sh`.

Non-goals: adding `cmsg` control-data buffers or batched `sendmmsg`/`recvmmsg` (owned by [`/quest/m1/linux-cmsg-and-batched-udp.md`](/quest/m1/linux-cmsg-and-batched-udp.md)), modeling `io_uring` (planned separately in [PR #15](https://github.com/kixel-ai/rattle/pull/15) `quest/m2/linux-io-uring.md`, which owns `Closes #10`), or adding new surface language features.

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10)): ✅ split `#10` into near-term `m1` UDP work (this `[S]` `setsockopt` quest plus [`/quest/m1/linux-cmsg-and-batched-udp.md`](/quest/m1/linux-cmsg-and-batched-udp.md)) and a separate `[L]` `m2` PR for `io_uring` ([PR #15](https://github.com/kixel-ai/rattle/pull/15), `quest/m2/linux-io-uring.md`, which owns `Closes #10`).

- **Linux call table & code generation (`rattle/logic/linux/`):**
  - Add the `setsockopt` rows (`UDP_SEGMENT`, `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER`—all covered by `SOL_UDP` `[ int ]` and `SOL_IP` `upTo IP_PROTOCOL` in `X86User/Linux/External/Rows.antt:670-696`) to [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt), then regenerate via `rattle/bootstrap/mounts/generate.sh`, [`rattle/logic/linux/generate.sh`](/rattle/logic/linux/generate.sh), and `rattle/library/std/generate-linux.sh`.
- **Additive `std` wrappers & proofs (`rattle/library/std/`):**
  - Expose proven wrappers under [`rattle/library/std/src/net/socket/options.rt`](/rattle/library/std/src/net/socket/options.rt) / [`rattle/library/std/src/os/linux/net.rt`](/rattle/library/std/src/os/linux/net.rt).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` after modifying `rattle/logic/linux/` so Bazel checks against the updated stated logic hash.
  - Re-prove affected standard library crates (`os`, `std`) plus `//compiler:proved` and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native x86-64 Linux loopback UDP tests exercising `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER`, and `UDP_SEGMENT`/`UDP_GRO` (gracefully tolerating kernels/loopback interfaces that report `ENOPROTOOPT`/`EOPNOTSUPP` for GSO/GRO).

## Related

- [Add Linux io_uring, batched UDP (sendmmsg/recvmmsg), and UDP offload/metadata socket options to std::os::linux](https://github.com/kixel-ai/rattle/issues/10) - covers the `setsockopt` portion; [PR #15](https://github.com/kixel-ai/rattle/pull/15) (`quest/m2/linux-io-uring.md`) owns `Closes`
- [Add proven Linux cmsg control-data and batched UDP (sendmmsg/recvmmsg) support](/quest/m1/linux-cmsg-and-batched-udp.md) - sibling `m1` quest for `cmsg` and batched UDP syscalls

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running native Linux UDP tests require x86-64 Linux
