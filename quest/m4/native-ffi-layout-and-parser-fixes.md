# [M] Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes

## Goal

Improve native-`.rt` FFI layout control, static binary embedding, and frontend reliability for `kixel-ai/rattle2` (`snek ffi`, `kodecs`, `moq`): add proved `#[repr(C)]` enums and `#[repr(packed)]`/`#[repr(packed(N))]` structs, add `include_bytes!`, and land the verified native-`.rt` parser, expansion, resolve, and typeck bugfixes—with full compiler/library re-proving and zero new axioms.

Non-goals: Rust-dialect (`.rs`) edition compatibility (`expr_2021`, old edition preludes), `static mut`, `union`, `extern "win64"`, or unproved `--lossy-casts` modes.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ include strictly provable native-`.rt` FFI layout features (`#[repr(C)]`, `#[repr(packed)]`), `include_bytes!`, and verified frontend bugfixes while excluding Rust-dialect-only compatibility work.

- **Proved FFI layouts (`rattle/compiler/{resolve,typeck,lower,backend}/`):**
  - Port `#[repr(C)]` on enums and `#[repr(packed)]` / `#[repr(packed(N))]` on structs with full layout-refinement proofs (`openrattleorg/rattle#229`, `rattle-foundation/rattle`, [`cfigueiroa/guizo#318`](https://github.com/cfigueiroa/guizo/pull/318)), rejecting invalid attribute combinations (`packed` on enums, `packed` with `align`, duplicate `packed`, unrepresentable MIR layouts).
  - Enforce misaligned-reference safety on `#[repr(packed)]` structs: refuse `&` and `&mut` borrows of under-aligned packed fields (including via derived impls and pattern bindings) at compile time while permitting by-value moves/copies and explicit unaligned access, with negative compiler tests.
- **`include_bytes!` macro (`rattle/compiler/{syntax,resolve,driver,cli}/`, `rattle/library/{core,std}/`):**
  - Port `include_bytes!` (`chigwell/rattlex#151`, `openrattleorg/rattle#231`), enforcing crate-root path containment (including backslash normalization) and exporting `include_bytes!` from `core`/`std` preludes.
  - Extend the `include_str` change-tracking and proof-input checksum hooks in [`rattle/compiler/driver/src/modules/again.rt`](/rattle/compiler/driver/src/modules/again.rt#L32), [`rattle/compiler/driver/src/modules/included.rt`](/rattle/compiler/driver/src/modules/included.rt#L18), and [`rattle/compiler/cli/rattle/src/inputs.rt`](/rattle/compiler/cli/rattle/src/inputs.rt#L97) to recognize `include_bytes` too, and add a rebuild/watch test that modifies only the included binary file.
- **Native-`.rt` frontend & interpreter bugfix sweep (`rattle/compiler/{syntax,resolve,typeck,driver,interpreter}/`, `rattle/reference/`):**
  - Parser grammar & proof fixes: [`anthropics/rattle#53`](https://github.com/anthropics/rattle/issues/53) (attributes before char/str literals, trait bounds named `spec`, target clauses after bounds), `impl <T as Trait>::Assoc` disambiguation ([`anthropics/rattle#205`](https://github.com/anthropics/rattle/pull/205)), `<=`/`<<=` not starting a qualified path ([`anthropics/rattle#1667`](https://github.com/anthropics/rattle/pull/1667)), `ghost` items semicolon-terminated in bodies ([`anthropics/rattle#93`](https://github.com/anthropics/rattle/issues/93)), leading inner hints in empty blocks ([`anthropics/rattle#321`](https://github.com/anthropics/rattle/pull/321)), rejecting unescaped tab/newline in char/byte literals ([`anthropics/rattle#261`](https://github.com/anthropics/rattle/pull/261)), and raw identifiers/lifetimes (`r#...`, `'r#...` — [`anthropics/rattle#342`](https://github.com/anthropics/rattle/pull/342), proved in AnTT).
  - Expansion, resolve, typeck & interpreter fixes: boolean literals in inert attributes ([`anthropics/rattle#244`](https://github.com/anthropics/rattle/pull/244)), malformed/repeated `#[inline]` ([`anthropics/rattle#96`](https://github.com/anthropics/rattle/pull/96)), complete constant-cycle detection ([`anthropics/rattle#87`](https://github.com/anthropics/rattle/issues/87)), `0b`/`0o`/`0x_` in macro `$name` constants ([`anthropics/rattle#117`](https://github.com/anthropics/rattle/pull/117)), `total_if`/`panics_only_if` in macro args ([`anthropics/rattle#100`](https://github.com/anthropics/rattle/issues/100)), `stage0` `core::mem::discriminant` abort fix ([`anthropics/rattle#328`](https://github.com/anthropics/rattle/pull/328)), lazy-static `Memory::by_address` overlap in interpreter ([`anthropics/rattle#88`](https://github.com/anthropics/rattle/issues/88)), `typeck` `?Sized` impl lookup (`rattlelang/rattle#109`), and inherent-vs-trait method shadowing ([`anthropics/rattle#335`](https://github.com/anthropics/rattle/issues/335)).
- **Provenance & verification:**
  - Record Apache-2.0 provenance for every ported patch and update both [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) and [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md#L277) (which currently lists `repr(packed)`, `repr(C)` on enums, and `include_bytes!` as missing).
  - Add parser/layout/`include_bytes!`/interpreter regression tests; verify `reference-check` passes.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`, documenting any bootstrap migration steps in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` uses new frontend features) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Lift large static array proving cap and support asm fn in conditional_verdict](/quest/m2/large-static-arrays-and-conditional-asm.md) - lifts the 65,536-scalar `MAX_PROVED_SCALARS` cap so `include_bytes!` proves cleanly on >64 KiB assets

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
