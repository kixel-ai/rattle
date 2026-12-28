# [M] Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime

## Goal

Land proved runtime, allocator, networking, and O3 codegen fixes for native x86-64 Linux servers (directly supporting `kixel-ai/rattle2`'s native QUIC/MoQ relay): fix `library/heap` VMA exhaustion (~64 GiB) and 1.5–2 MiB page-reuse leaks, fix `Global` shrink-to-zero leaks, close `std::net` DNS parsing/backlog bugs, add bounds-panic index/length reporting, and port proved O3 `borrowing_sub` (`sbb`), Vec-append register hoisting, and `thread::join` slot reuse—all with zero new axioms and full re-proving.

Non-goals: unproved allocator shortcuts, modifying `x86-model` syscalls beyond existing Linux models, or adding Rust-dialect (`.rs`) networking shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ bundle proved native-server allocator, networking, diagnostic, and O3 runtime fixes into a focused `m4` quest.

- **Allocator & heap fixes ([`rattle/library/heap/src/`](/rattle/library/heap/src/), [`rattle/library/alloc/src/alloc.rt`](/rattle/library/alloc/src/alloc.rt)):**
  - Port [`rattle-foundation/rattle#569`](https://github.com/rattle-foundation/rattle/issues/569) in [`rattle/library/heap/src/alloc.rt`](/rattle/library/heap/src/alloc.rt): track large-mapping reservations/retirements and switch to neutral mapping sizes under VMA pressure so Linux can merge adjacent VMAs instead of failing around 64 GiB under default `vm.max_map_count`. Update the 64 GiB VMA limit note in [`rattle/library/heap/README.md`](/rattle/library/heap/README.md#L28) to match the new behavior.
  - Port `cykaan/rattle-tr` commit `00e77948d` in [`rattle/library/heap/src/alloc/kept.rt`](/rattle/library/heap/src/alloc/kept.rt): fix 1.5–2 MiB blocks failing to find their kept pages after a smaller block reused the mapping.
  - Port `rattlelang/rattle#108` in [`rattle/library/alloc/src/alloc.rt`](/rattle/library/alloc/src/alloc.rt#L250): free the backing block in `resize` when `new_size == 0` instead of forwarding zero-size shrinkage to `global::reallocate` without freeing.
- **`std::net` DNS & TCP fixes ([`rattle/library/std/src/net/dns/`](/rattle/library/std/src/net/dns/), [`rattle/library/std/src/net/tcp.rt`](/rattle/library/std/src/net/tcp.rt)):**
  - Reject malformed CNAME records with trailing RDATA bytes ([`anthropics/rattle#1611`](https://github.com/anthropics/rattle/pull/1611)), reject reserved DNS label prefixes in `after_name` ([`anthropics/rattle#1626`](https://github.com/anthropics/rattle/pull/1626)), ignore trailing comments on `options` lines in `resolv.conf` ([`anthropics/rattle#1624`](https://github.com/anthropics/rattle/pull/1624)), preserve IPv6 zone scope IDs on nameservers (`openrattleorg/rattle#148`), and allow `TcpListener` backlog > 128 ([`anthropics/rattle#1439`](https://github.com/anthropics/rattle/pull/1439)).
- **Proved O3, runtime, bounds-panic, and float-logic fixes:**
  - Port proved O3 lowering of `borrowing_sub` by a constant via `sbb` ([`anthropics/rattle#1447`](https://github.com/anthropics/rattle/issues/1447), proved in `rattle-foundation/rattle`) and proved O3 load-motion hoisting of `Vec` length in append loops (`cykaan/rattle-tr` commit `410916046` in [`rattle/compiler/backend/codegen/optimizing/passes/simplify/src/motion/`](/rattle/compiler/backend/codegen/optimizing/passes/simplify/src/motion/)).
  - Port standalone runtime `thread::join` region/guard slot reuse (`rattle-foundation/rattle` for [`anthropics/rattle#1449`](https://github.com/anthropics/rattle/issues/1449) in [`rattle/compiler/backend/runtime/src/`](/rattle/compiler/backend/runtime/src/)).
  - Report index and length in slice/index bounds panics ([`anthropics/rattle#91`](https://github.com/anthropics/rattle/pull/91), proved in `xymoxy/rattle` & `rattle-foundation/rattle#125`).
  - Enable missing `char` and `string` extensions in [`rattle/logic/floats/antt-project.json`](/rattle/logic/floats/antt-project.json) ([`anthropics/rattle#39`](https://github.com/anthropics/rattle/pull/39)).
- **Provenance & verification:**
  - Record Apache-2.0 provenance for every ported patch.
  - Add regression tests for VMA-pressure alternating large allocations, 1.5–2 MiB reuse, shrink-to-zero, malformed DNS packets, `sbb`/append-loop O3 shapes, and bounds-panic messages; verify O3 differential parity against the MIR interpreter.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle`, runs heap VMA/O3 tests, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
