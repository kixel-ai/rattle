# [S] Lift large static byte-array proving cap above 65,536 scalars

## Goal

Lift or stream the 65,536-scalar (`MAX_PROVED_SCALARS`) and 10,000-element (`MAX_PROVED_ELEMENTS`) static-array proving ceiling so `include_bytes!` and large `&'static [u8]` / lookup tables (>64 KiB TLS roots, codec tables, assets) prove cleanly in O(1) AnTT time without expanding hundreds of thousands of individual scalar terms.

Non-goals: implementing `include_bytes!`, `#[repr(C)]` enums, or `#[repr(packed)]` structs themselves (owned by [`/quest/m4/native-ffi-layout-and-parser-fixes.md`](/quest/m4/native-ffi-layout-and-parser-fixes.md)), or supporting `asm fn` in `rattle conditional-verdict` (owned by [`/quest/m2/conditional-verdict-asm-fn.md`](/quest/m2/conditional-verdict-asm-fn.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ lift the static byte-blob proving limit in `m2` (deduplicated against PR `#26`'s `m4` `include_bytes!` quest) so >64 KiB embedded assets prove cleanly.

- **Large static byte-array / scalar-blob proving ([`rattle/compiler/limits/src/lib.rt:200-209`](/rattle/compiler/limits/src/lib.rt#L200-L209), `rattle/compiler/proving/{goals,proof-terms,prover}/`):**
  - Today `MAX_PROVED_ELEMENTS = 10_000` and `MAX_PROVED_SCALARS = 1 << 16` are enforced across [`goals/src/mentions.rt:193`](/rattle/compiler/proving/goals/src/mentions.rt#L193), [`goals/src/cells.rt:61`](/rattle/compiler/proving/goals/src/cells.rt#L61), [`goals/src/tables.rt:265`](/rattle/compiler/proving/goals/src/tables.rt#L265), [`goals/src/values.rt:71`](/rattle/compiler/proving/goals/src/values.rt#L71), [`proof-terms/src/callees/statics/aggregates.rt:67`](/rattle/compiler/proving/proof-terms/src/callees/statics/aggregates.rt#L67), and [`prover/src/constants/scalars.rt:381`](/rattle/compiler/proving/prover/src/constants/scalars.rt#L381), causing any `&'static [u8; N]` or `include_bytes!` blob over 64 KiB to be rejected during proving.
  - Represent large scalar/byte-array statics above `MAX_PROVED_SCALARS` as opaque-contents-with-exact-length (preserving `length s ≡ N` and `Each s (λ b. b < 256)` without expanding 100k+ individual scalar terms in AnTT, while preserving exact byte emission in MIR/object files) so contracts that only need bounds/length/slice validity prove in O(1) AnTT time while small arrays keep full element-wise evaluation.
  - Update [`rattle/compiler/proving/proof-terms/README.md`](/rattle/compiler/proving/proof-terms/README.md) to document the lifted byte-blob behavior and add regression tests proving a >128 KiB static `[u8; N]` table.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - `m4` quest adding `include_bytes!`, `#[repr(C)]` enums, and `#[repr(packed)]` structs
- [Support asm fn routines in rattle conditional-verdict](/quest/m2/conditional-verdict-asm-fn.md) - sibling `m2` FFI/hosted verdict fix

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running large-static proof tests, and proving `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
