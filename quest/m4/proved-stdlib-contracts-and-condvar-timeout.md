# [M] Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts

## Goal

Add proved timed waits (`Condvar::wait_timeout` and `Condvar::wait_timeout_while`) to `std::sync::Condvar` and systematically strengthen under-specified native-`.rt` contracts across `library/core`, `library/alloc`, and `library/std` using verified community proofs—eliminating manual workarounds in downstream `kixel-ai/rattle2`, `moq`, `kodecs`, and `klaw` crates with zero new axioms.

Non-goals: adding unmodeled `read_volatile`/`write_volatile` or unproved `std::process` shims (modeled `BulkOp::zeroize_bytes` and narrow external-child `std::process::Command` have dedicated quests), adding Rust-dialect (`.rs`) collection adapters (`LooseMap`/`LooseSets`/`LooseHeap`), or weakening any existing stdlib contract.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ limit stdlib additions strictly to zero-axiom proved native-`.rt` APIs and contract strengthenings, keeping unmodeled `volatile` ([`anthropics/rattle#1773`](https://github.com/anthropics/rattle/issues/1773)) and unproved `std::process` ([`anthropics/rattle#1768`](https://github.com/anthropics/rattle/issues/1768)) out of this quest (handled separately via modeled `BulkOp::zeroize_bytes` in `m1` and narrow modeled external-child `std::process::Command` in `m4`).

- **Proved `Condvar::wait_timeout` & `wait_timeout_while` ([`rattle/library/std/src/sync/mutex/condvar.rt`](/rattle/library/std/src/sync/mutex/condvar.rt), [`rattle/library/std/src/sync/futex.rt`](/rattle/library/std/src/sync/futex.rt)):**
  - Port [`openrattleorg/rattle#1356`](https://github.com/openrattleorg/rattle/issues/1356) (also in `rattle-foundation/rattle`): expose `WaitTimeoutResult`, `Condvar::wait_timeout`, `Condvar::wait_timeout_while`, and `MutexGuard::wait_at_most` over the existing proved `futex::wait_timeout` primitive, directly advancing `kixelated`'s wishlist [`anthropics/rattle#1774`](https://github.com/anthropics/rattle/issues/1774). Update [`rattle/library/std/README.md`](/rattle/library/std/README.md#L133) (which currently states "A `Condvar` has no timed wait").
- **Strengthened native `core` contracts ([`rattle/library/core/src/`](/rattle/library/core/src/)):**
  - Port proved contracts from [`chigwell/rattlex`](https://github.com/chigwell/rattlex) (`#266`–`#280`) and `rattle-foundation/rattle` (`#17`, `#87`, `#235`, `#448`, `#881`):
    - [`rattle/library/core/src/array/`](/rattle/library/core/src/array/) & [`rattle/library/core/src/option/`](/rattle/library/core/src/option/): `array::from_mut` contents & write-back, array `Index`/`IndexMut` write-back, array iterator `size_hint` & `as_slice`/`as_mut_slice`, `Option::as_mut_slice` contents & write-back.
    - [`rattle/library/core/src/result.rt`](/rattle/library/core/src/result.rt): `or_else`, `map_or_else`, `inspect`, `inspect_err`, and discarded-value drop guarantees.
    - [`rattle/library/core/src/slice/`](/rattle/library/core/src/slice/) & [`rattle/library/core/src/num/`](/rattle/library/core/src/num/): slice pointer range endpoints, `isolate_lowest_one`/`isolate_highest_one` & `min_value`/`max_value` for all integer widths, `f32`/`f64` `is_normal`/`is_subnormal`/`abs_sub`/`to_int_unchecked`/angle/algebraic contracts, `MaybeUninit::as_mut_ptr`, `encode_utf8` tail preservation, `parse` exact error kinds, and `Pending::poll`.
- **New `alloc`/`std` APIs & strengthened contracts (`rattle/library/alloc/`, `rattle/library/std/`):**
  - Add new proved public APIs `Vec::into_raw_parts` and `String::into_raw_parts` (`openrattleorg/rattle#21`, not yet present in our tree), and strengthen the internal `pub(super) fn neighbors_mut` contract on `Gap` in [`rattle/library/alloc/src/vec/gap.rt`](/rattle/library/alloc/src/vec/gap.rt#L141) (`rattle-foundation/rattle#87`).
  - Strengthen contracts on existing `Vec` `Index`/`IndexMut`, `fmt::Write::write_char` UTF-8 effects, `PathBuf` deref byte preservation, `RefCell` reader count (`rattlelang/rattle#105`), collection `extend`/`size_hint`, `to_owned`, and `str`/`CStr`/UTF-16 decoding.
  - Skip any Rust-dialect-only (`lang/rust/`) loose-collection wrappers; keep every contract on native `.rt` modules.
- **Provenance & verification:**
  - Record Apache-2.0 provenance (repo, PR/commit SHA, author) for every ported contract and proof.
  - Add caller proof tests exercising each strengthened `ensures` clause and `Condvar::wait_timeout`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` if any compiler/logic file changes, and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Add crypto SIMD (AES, SHA-512) and modeled zeroize_bytes MIR ops](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - modeled zero-axiom secret wiping replacing unmodeled `volatile` (`#1773`)
- [Optimize HashMap to single allocation and add streaming fmt::Write builders](/quest/m4/hashmap-single-alloc-and-streaming-fmt.md) - complementary `m4` stdlib performance quest
- [Add narrow modeled external-child std::process::Command](/quest/m4/std-process-command.md) - modeled zero-axiom child spawning replacing unproved `std::process` (`#1768`)

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
