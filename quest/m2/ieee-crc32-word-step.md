# [M] Add a proved IEEE CRC32 word step to MIR and core

## Goal

`core` has a proved step of the IEEE 802.3 CRC32 (reflected polynomial `0xedb88320`) for a `u8`, `u16`, `u32` or `u64` of input. It reaches exported MIR as an operation of its own, so that `kixel-ai/snek` can lower it to ARMv8's `crc32b`/`h`/`w`/`x`.

Non-goals: CRC32C (`0x82f63b78`, which is what x86's `crc32` instruction computes), an operation on whole slices, since its loop would be unproved backend code, O3 instruction selection, or the lowering itself, which [snek's quest](https://github.com/kixel-ai/snek/blob/main/quest/m21/lower-crc32-ieee.md) owns.

## Plan

Decided 2027-01-02 (triage, `/quest-import` `#271`): ✅ a word step like `sha256_rounds`, behind a measurement (rejected: a bulk slice operation; host FFI to `crc32fast`; adding the operation unmeasured, since `widening_carryless_mul` already lowers to `PMULL` and `PCLMULQDQ`, and a new intrinsic costs a bootstrap bridge).

- **0. Measure before touching MIR.** On a real `aarch64` host, compare a chain of `crc32x` with `PMULL` folding, on 384-byte and 64 KiB buffers, next to the proved table that takes 16 bytes per step (3.04 GiB/s on Neoverse-V3, per [snek #992](https://github.com/kixel-ai/snek/issues/992)). 384 bytes is the chunk that `moq-dev/robots#99` exports. If folding is as fast at 384 bytes, don't add the operation: prove a folding `update` over `widening_carryless_mul` in `core` instead, say so on `#271` and snek `#992`, and finish with that.
- **1. Specification.** Beside `carryless_product` in [`Bits.antt`](/rattle/logic/semantics/language/src/Bits.antt#L44-L48), define one bit's step: shift right, and exclusive-or the polynomial if the bit shifted out was 1. A step of `n` bits starts from the state exclusive-or the input and repeats that `n` times.
  - The operation takes and gives the raw state. The initial and final inversions belong to the caller, as with the ARM instructions.
  - Prove that a wider step equals the steps of its bytes, lowest first. That fixes the byte order, and lets a caller split its input anywhere.
- **2. MIR and the front end.** Follow [PR `#208`](https://github.com/kixel-ai/rattle/pull/208) through `logic/semantics`, `compiler/{mir,encoding,lower,interpreter}`, `compiler/proving/quote` and the recheck types, and append tags without renumbering. Give baseline a proved lowering, and let O3 decline it. The state is always `u32` while the input's width varies, so model its typing on the shifts and not on `carryless_mul`.
- **3. `core` API.** Safe, `const` and `#[total]` functions for the four widths, documented with the polynomial, the raw state, and the difference from CRC32C. No slice function: `ros_mcap` and `snek_archive` already own those loops.
- **4. Bootstrap.** `library/core` can't call an intrinsic that its seed doesn't know, so this takes two commits, as [`bootstrap/README.md`](/rattle/bootstrap/README.md) describes: first the compiler, then `core` once Nightly has published that seed. Land them as two PRs, and keep this quest until the second.
- **Tests:** in the interpreter, baseline and O3: `"123456789"` gives `0xcbf43926`, empty input, every width against the one-bit definition, and random splits of a buffer. A test with CRC32C's polynomial must fail.
- **Verification:** `quest test --tier pr`, the seeded 5-stage bootstrap with stages 4 and 5 identical, and no new axiom or `unproved` module.

## Closes

- [#271](https://github.com/kixel-ai/rattle/issues/271)

## Related

- [Add crypto SIMD (AES, SHA-512) and tested-retention zeroize_bytes MIR ops](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - the same path for new operations, and the same two-step bootstrap

## Hosts

- linux
- x86_64 - bootstraps, and proves `logic/semantics`, `library/core` and `//compiler:proved`
- aarch64 - step 0 measures `crc32x` against `PMULL`
