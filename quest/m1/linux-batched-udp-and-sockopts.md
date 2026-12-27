# [M] Add proven Linux batched UDP (sendmmsg/recvmmsg), cmsg, and UDP offload/metadata setsockopt wrappers

## Goal

Expose proven, additive `std::os::linux` / `std::io` / `std::net` wrappers for batched UDP (`sendmmsg`, `recvmmsg`), control-data (`cmsg`) support on `send_message`/`receive_message`, and QUIC UDP offload/metadata socket options (`UDP_SEGMENT`, `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER`)—all already modeled in [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L625-L696)—so native x86-64 Rattle QUIC relays in `kixel-ai/rattle2` can drop their C UDP shim and foreign axioms.

Non-goals: adding new surface language features, modeling Linux `io_uring` (tracked separately as an `[L]` quest in `m2` that closes `#10`), or changing `x86-model`'s existing syscall semantics beyond verifying alignment with [`rattle/logic/linux/table/model.lock`](/rattle/logic/linux/table/model.lock).

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#10`](https://github.com/kixel-ai/rattle/issues/10)): ✅ split `#10` into (1) this `[M]` `m1` quest for the syscalls and socket options already modeled in `x86-model/x86-user`, and (2) a separate `[L]` `m2` quest for modeling and exposing `io_uring` (which owns `Closes #10`; rejected: deferring `io_uring` to a separate issue; closing `#10` to keep the C shim).

- **Linux call table & signatures (`rattle/logic/linux/`):**
  - Add `sendmmsg`, `recvmmsg`, and the missing `setsockopt` rows (`UDP_SEGMENT`, `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, `IP_MTU_DISCOVER` — matching the `SOL_UDP` and `SOL_IP` ranges already accepted in `X86User/Linux/External/Rows.antt:670-696`) to [`rattle/logic/linux/calls/src/Calls.antt`](/rattle/logic/linux/calls/src/Calls.antt) and regenerate [`rattle/logic/linux/signatures/`](/rattle/logic/linux/signatures) via [`rattle/logic/linux/generate.sh`](/rattle/logic/linux/generate.sh).
  - Verify `sendmsg`/`recvmsg` `cmsg` control-buffer handling (`inSized 7`, `outPartialSized 7` in `Rows.antt:626-649`) is exposed cleanly in `rattle/logic/linux/signatures/` without permitting unsafe file-descriptor passing (`SCM_RIGHTS` stays ruled out unless explicitly proved).
- **Additive `std` wrappers & proofs (`rattle/library/std/`):**
  - Extend [`rattle/library/std/src/io/messages.rt`](/rattle/library/std/src/io/messages.rt) (or add companion batched/control-data functions alongside `send_message`/`receive_message`) with proven `send_messages` / `receive_messages` (`sendmmsg`/`recvmmsg`) and optional `cmsg` control-buffer slices, updating `rattle/library/std/README.md` (which currently documents no control data).
  - Add proven `setsockopt` / `getsockopt` wrappers for `UDP_SEGMENT` (GSO), `UDP_GRO`, `IP_RECVTOS`, `IP_PKTINFO`, and `IP_MTU_DISCOVER` under [`rattle/library/std/src/net/socket/options.rt`](/rattle/library/std/src/net/socket/options.rt) / [`rattle/library/std/src/os/linux/net.rt`](/rattle/library/std/src/os/linux/net.rt).
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` after modifying `rattle/logic/linux/` so Bazel checks against the updated stated logic hash.
  - Re-prove all affected standard library crates (`os`, `std`) plus `//compiler:proved` and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add native x86-64 Linux loopback UDP tests exercising batched `sendmmsg`/`recvmmsg`, `IP_RECVTOS`/`IP_PKTINFO`/`IP_MTU_DISCOVER`, and GSO/GRO socket options (gracefully handling kernels/environments where GSO/GRO is unsupported on loopback).

## Related

- [Add Linux io_uring, batched UDP (sendmmsg/recvmmsg), and UDP offload/metadata socket options to std::os::linux](https://github.com/kixel-ai/rattle/issues/10) - covers the already-modeled batched UDP, `cmsg`, and `setsockopt` portion of `#10`; the `io_uring` quest owns `Closes`

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving `logic/linux` + `std` + `//compiler:proved`, and running native Linux UDP tests require x86-64 Linux
