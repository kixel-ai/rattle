# [M] Optimize HashMap to single allocation and add streaming fmt::Write builders

## Goal

Eliminate two persistent stdlib heap-allocation hotspots across `moq`, `klaw`, and `rattle2`: (1) merge `RawMap<K, V>`'s separate `HashTable` (`Block`) and `Slots<(K, V)>` heap allocations into a single aligned allocation (halving map allocations and cutting lookup cache misses), and (2) add a proved zero-allocation streaming formatting path for `write!`/`writeln!` modeled on `std::fmt::printing::Printer` so formatting into buffers, sockets, or writers no longer builds an intermediate heap `String` in `eager::Arguments`.

Non-goals: altering public `HashMap`/`HashSet` API signatures or weakening their functional AnTT contracts, changing `format!`'s heap-allocated `String` return value, or adding unproved Rust-dialect `LooseMap` shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ place these stdlib runtime optimizations in `m4` (independent of `m3`) alongside PR `#26`'s heap/stdlib hardening quests, strictly preserving zero-axiom full stdlib proofs.

- **Single-allocation `RawMap<K, V>` ([`rattle/library/std/src/collections/hash_map.rt:45-47`](/rattle/library/std/src/collections/hash_map.rt#L45-L47), [`rattle/library/std/src/collections/hash_table.rt`](/rattle/library/std/src/collections/hash_table.rt)):**
  - Today `RawMap<K, V>` owns two separate heap buffers (`table: HashTable` holding a `Block` and `slots: Slots<(K, V)>`), requiring two allocator round-trips per grow/create and two independent cache-line fetches per probe.
  - Combine the control-tag/mark `Block` bytes and the aligned `(K, V)` slot array into a single allocation with explicit padding/alignment layout proofs in `rattle/library/std/specs/Collections/` (handling arbitrary `align_of::<(K, V)>()`, zero-sized keys/values, and fallible `try_reserve` / custom `Allocator` from [`/quest/m1/seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md) cleanly).
  - Verify all `HashMap` and `HashSet` contracts (`Entry`, `Iter`, `Drain`, `Drop`, `Clone`, `try_*`) remain intact or strengthened with zero new axioms.
- **Zero-allocation streaming `write!`/`writeln!` ([`rattle/library/std/src/fmt/eager.rt:17`](/rattle/library/std/src/fmt/eager.rt#L17), [`rattle/library/std/src/fmt/printing.rt`](/rattle/library/std/src/fmt/printing.rt), `rattle/compiler/expand/`):**
  - Today `eager::Arguments` eagerly materializes the entire formatted message into `shown: String` on the heap before writing, whereas [`rattle/library/std/src/fmt/printing.rt`](/rattle/library/std/src/fmt/printing.rt) already demonstrates a total, `dyn`-free streaming `Printer` with a stack `[u8; 128]` batch for `print!`/`eprint!`.
  - Generalize that proved streaming builder pattern to a `Writer<'a, W>` (supporting `W: fmt::Write` and `W: io::Write`) and wire `write!`/`writeln!` macro expansion to stream pieces directly into `W` without allocating an intermediate `String`, preserving existing `format!` and `fmt::Arguments` behavior and total contracts.
- **Verification & benchmarks:**
  - Benchmark `HashMap` create/insert/lookup/drop allocation counts and throughput, and verify `write!` into a stack buffer (`[u8; N]` / `Cursor`) performs zero heap allocations.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` if `rattle/compiler/expand/` changes (confirming byte-identical stages 4 and 5 on `x86_64-linux`), and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - `m1` `Allocator` and `try_*` APIs that single-alloc `RawMap` must preserve
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - sibling `m4` stdlib quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` (if macro expansion changes) and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
