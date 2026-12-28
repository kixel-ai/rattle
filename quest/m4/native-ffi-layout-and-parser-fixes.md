# [M] Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes

## Goal

Improve native-`.rt` FFI layout control, static binary embedding, and frontend reliability for `kixel-ai/rattle2` (`snek ffi`, `kodecs`, `moq`): add proved `#[repr(C)]` enums and `#[repr(packed)]`/`#[repr(packed(N))]` structs, add `include_bytes!`, and land the verified native-`.rt` parser, expansion, resolve, and typeck bugfixes—with full compiler/library re-proving and zero new axioms.

Non-goals: Rust-dialect (`.rs`) edition compatibility (`expr_2021`, old edition preludes), `static mut`, `union`, `extern "win64"`, or unproved `--lossy-casts` modes.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ include strictly provable native-`.rt` FFI layout features (`#[repr(C)]`, `#[repr(packed)]`), `include_bytes!`, and verified frontend bugfixes while excluding Rust-dialect-only compatibility work.

- **Proved FFI layouts (`rattle/compiler/{resolve,lower,backend}/`):**
  - Port `#[repr(C)]` on enums and `#[repr(packed)]` / `#[repr(packed(N))]` on structs with full layout-refinement proofs (`openrattleorg#229`, `rattle-foundation`, [`cfigueiroa/guizo#318`](https://github.com/cfigueiroa/guizo/pull/318)), rejecting invalid combinations (`packed` on enums, `packed` with `align`, duplicate `packed`, unrepresentable MIR layouts).
- **`include_bytes!` macro (`rattle/compiler/{syntax,resolve,driver}/`, `rattle/library/{core,std}/`):**
  - Port `include_bytes!` (`chigwell/rattlex#151`, `openrattleorg#231`), enforcing crate-root path containment (including backslash normalization) and exporting `include_bytes!` from `core`/`std` preludes.
- **Native-`.rt` frontend & interpreter bugfix sweep (`rattle/compiler/{syntax,resolve,typeck,driver,interpreter}/`, `rattle/reference/`):**
  - Parser grammar & proof fixes: [`anthropics/rattle#53`](https://github.com/anthropics/rattle/issues/53) (attributes before char/str literals, trait bounds named `spec`, target clauses after bounds), `impl <T as Trait>::Assoc` disambiguation ([`#205`](https://github.com/anthropics/rattle/pull/205)), `<=`/`<<=` not starting a qualified path ([`#1667`](https://github.com/anthropics/rattle/pull/1667)), `ghost` items semicolon-terminated in bodies ([`#93`](https://github.com/anthropics/rattle/issues/93)), leading inner hints in empty blocks ([`#321`](https://github.com/anthropics/rattle/pull/321)), rejecting unescaped tab/newline in char/byte literals ([`#261`](https://github.com/anthropics/rattle/pull/261)), and raw identifiers/lifetimes (`r#...`, `'r#...` — [`#342`](https://github.com/anthropics/rattle/pull/342), proved in AnTT).
  - Expansion, resolve, typeck & interpreter fixes: boolean literals in inert attributes ([`#244`](https://github.com/anthropics/rattle/pull/244)), malformed/repeated `#[inline]` ([`#96`](https://github.com/anthropics/rattle/pull/96)), complete constant-cycle detection ([`#87`](https://github.com/anthropics/rattle/issues/87)), `0b`/`0o`/`0x_` in macro `$name` constants ([`#117`](https://github.com/anthropics/rattle/pull/117)), `total_if`/`panics_only_if` in macro args ([`#100`](https://github.com/anthropics/rattle/issues/100)), `stage0` `core::mem::discriminant` abort fix ([`#328`](https://github.com/anthropics/rattle/pull/328)), lazy-static `Memory::by_address` overlap in interpreter ([`#88`](https://github.com/anthropics/rattle/issues/88)), `typeck` `?Sized` impl lookup (`rattlelang#109`), and inherent-vs-trait method shadowing (`#335`).
- **Provenance & verification:**
  - Record Apache-2.0 provenance for every ported patch and document `#[repr(C)]`, `#[repr(packed)]`, and `include_bytes!` in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
  - Add parser/layout/`include_bytes!`/interpreter regression tests; verify `reference-check` passes.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`, documenting any bootstrap migration steps in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` uses new frontend features) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
