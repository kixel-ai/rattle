# [S] Lift large static array proving cap and support asm fn in conditional_verdict

## Goal

Remove two concrete FFI/asset blockers discovered in downstream Rust/Rattle repos: (1) lift or stream the 65,536-scalar (`MAX_PROVED_SCALARS`) and 10,000-element (`MAX_PROVED_ELEMENTS`) static-array proving ceiling so `include_bytes!` and large `&'static [u8]` / lookup tables (>64 KiB TLS roots, codec tables, assets) prove cleanly without flat per-byte AnTT expansion, and (2) fix `rattle conditional-verdict` so hosted programs calling foreign code can link verified `asm fn` routines instead of failing with `Error::NoAxiom(..., "it is an asm fn")`.

Non-goals: implementing `include_bytes!`, `#[repr(C)]` enums, or `#[repr(packed)]` structs themselves (owned by [`/quest/m4/native-ffi-layout-and-parser-fixes.md`](/quest/m4/native-ffi-layout-and-parser-fixes.md)), or proving arbitrary unverified inline assembly.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ keep these two surgical compiler fixes in `m2` (deduplicated against PR `#26`'s `m4` `include_bytes!`/`repr` quest) so large binary embeddings and hosted FFI programs using verified `asm fn` work cleanly together.

- **Large static byte-array / scalar-blob proving (`rattle/compiler/limits/src/lib.rt`, `rattle/compiler/proving/{goals,proof-terms,prover}/`):**
  - Today [`rattle/compiler/limits/src/lib.rt:200-209`](/rattle/compiler/limits/src/lib.rt#L200-L209) caps proved constants/statics at `MAX_PROVED_ELEMENTS = 10_000` and `MAX_PROVED_SCALARS = 1 << 16` (enforced across [`goals/src/mentions.rt:193`](/rattle/compiler/proving/goals/src/mentions.rt#L193), [`goals/src/cells.rt:61`](/rattle/compiler/proving/goals/src/cells.rt#L61), [`goals/src/tables.rt:265`](/rattle/compiler/proving/goals/src/tables.rt#L265), [`goals/src/values.rt:71`](/rattle/compiler/proving/goals/src/values.rt#L71), [`proof-terms/src/callees/statics/aggregates.rt:67`](/rattle/compiler/proving/proof-terms/src/callees/statics/aggregates.rt#L67), and [`prover/src/constants/scalars.rt:381`](/rattle/compiler/proving/prover/src/constants/scalars.rt#L381)), causing any `&'static [u8; N]` or `include_bytes!` blob over 64 KiB to be rejected during proving.
  - Represent large scalar/byte-array statics above `MAX_PROVED_SCALARS` as opaque-contents-with-exact-length (plus chunked/hash-bound static bytes in MIR/object emission, preserving `length s ≡ N` and `Each s (λ b. b < 256)` without expanding 100k+ individual scalar terms in AnTT) so contracts that only need bounds/length/slice validity prove in O(1) AnTT time while small arrays keep full element-wise evaluation.
  - Update [`rattle/compiler/proving/proof-terms/README.md`](/rattle/compiler/proving/proof-terms/README.md) to document the lifted byte-blob behavior and add regression tests proving a >128 KiB static `[u8; N]` table.
- **`asm fn` support in `rattle conditional-verdict` ([`rattle/compiler/proving/prover/src/verdict/assuming.rt`](/rattle/compiler/proving/prover/src/verdict/assuming.rt), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L582)):**
  - Currently `assuming.rt:202-204` rejects every `asm fn` with `Error::NoAxiom(..., "it is an asm fn")` and hardcodes `has_routines: false` at line 304, preventing any FFI/hosted program checked via `conditional_verdict` from linking verified `asm fn` crates.
  - Thread `allows_avx512`, `assembling::uses_avx512`, `assembling::define`, `has_routines: !assembled.is_empty()`, and `note_processor` into `Prover::check_assuming` and `proofs::conditional_verdict` / `hosted::write_executable`, matching `verdict.rt`'s proved routine verification path with zero new axioms.
  - Add an integration test proving a hosted crate with both an `extern "C"` import and a verified `asm fn` passes `rattle conditional-verdict` and respects `--processor` AVX-512 gating.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - `m4` quest adding `include_bytes!`, `#[repr(C)]` enums, and `#[repr(packed)]` structs
- [Admit AVX-512 IFMA, VBMI, and VBMI2 instructions in asm fn](/quest/m4/proved-avx512-ifma-vbmi-intrinsics.md) - `m4` `asm fn` consumers that benefit from `conditional_verdict` routine support

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running `conditional_verdict` + large-static proof tests, and proving `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
