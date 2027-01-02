# [L] Prove static tables of over 250,000 scalars

## Goal

A static or a constant that is an array of any number of scalars, such as a 1 MiB `include_bytes!`, proves in AnTT time that doesn't grow with its length. Its contracts still know its length and that each element is in its type's range.

Plain tables of up to 250,000 scalars prove today. AnTT checks each table once per crate in time linear in its length. Borrows cite that check. Statics that hold a cell still have a limit of 65,536 scalars per table.

The [native layout and parser quest](/quest/m4/native-ffi-layout-and-parser-fixes.md) owns `include_bytes!`, `#[repr(C)]` enums and `#[repr(packed)]` structs. Computing individual elements of an opaque table is out of scope.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ lift the static byte-blob proving limit in `m2` (deduplicated against PR `#26`'s `m4` `include_bytes!` quest) so >64 KiB embedded assets prove cleanly.

The decided form still stands: a table above `MAX_PROVED_SCALARS` has opaque contents and an exact length, with `length s ≡ N` and `Each s (λ b. b < 256)`, while its bytes in the object file stay exact, and small arrays keep full evaluation.

✅ On 2026-12-29 the [maintainer approved](https://github.com/kixel-ai/rattle/pull/47#issuecomment-8190288357) landing the 250,000-scalar cap first. This quest stays open for the O(1) opaque byte-blob form.

- **What stops it:** a static's MIR is quoted as a `next_constant` for each element (`rattle/compiler/proving/quote/src/bodies.rt`). AnTT refuses a term that nests over 261,888 levels, so `MAX_PROVED_SCALARS` in [`rattle/compiler/limits/src/lib.rt`](/rattle/compiler/limits/src/lib.rt) is 250,000. AnTT's step limit isn't reached there, even for `u128` or `char`, except beside a cell, between 131,073 and 180,000 bytes, so `MAX_SCALARS_BESIDE_CELLS` is 65,536.
- **Quote a blob as one term:** give the logic a form for bytes, such as a count and one number whose digits they are, that unfolds to `next_constant`. The quoter is proved against `rattle/compiler/proving/quote/specs/Bodies.antt`, and verdicts rest on it, so change the two together.
  - *Community reference (Apache-2.0):* [`rattle-foundation/rattle#925`](https://github.com/rattle-foundation/rattle/pull/925) (`0a3c92d4`, also ported in `openrattleorg/rattle#8951` `f8749a93`) packs 16 bytes into one `ℕ` (`sixteen_bytes NUMBER REST`) with a 134-line proved `puts_back` lemma, giving 16× shallower AST depth and lifting exact proved strings & byte tables to 1 MiB. Use `sixteen_bytes` either as a clean stepping stone for exact byte-string/small-table quoting or alongside the O(1) opaque-blob lemma for tables above the exact-evaluation cap.
- **Accept it by a lemma:** prove once for all blobs that `array_reader` accepts one and that it has its length (`rattle/logic/checker/src/Proofs/Constants.antt`), instead of computing over its elements.
- **Then look at the verdict:** it computes each static's first bytes (`rattle/logic/contracts/src/Proofs/Loading.antt`), which has to stop growing too.
- Raise the case `many_scalars` in `rattle/compiler/proving/proof-terms/tests/unsupported`, and extend `tests/examples/constants/large`.
- Rebuild the compiler, and prove the library, `//compiler:proved` and `//compiler:verdicts` with no new axiom.

## Related

- [Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - adds `include_bytes!`, whose files can exceed 250,000 bytes

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `//compiler:proved` and `//compiler:verdicts`
