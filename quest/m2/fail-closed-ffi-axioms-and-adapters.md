# [M] Make FFI axiom validation, C-ABI enum adapters, and libc symbol boundaries fail closed

## Goal

Close the silent C-ABI and foreign-axiom soundness holes where invalid foreign signatures or return values pass verification: refuse raw-pointer/`NonNull` foreign imports lacking memory-ownership clauses unless explicitly marked as opaque handles, validate pointee layouts and replace the blanket `core` struct exemption with an explicit FFI-safe allowlist, validate C-to-Rattle enum discriminants and `char` scalar values in FFI adapters, and refuse `#[unsafe(no_mangle)]` / `export_name` exports that silently shadow imported or libc symbols.

Non-goals: verifying C/Rust foreign implementations or libc, adding `#[repr(C)]`/`#[repr(packed)]` struct layout features (owned by [`/quest/m4/native-ffi-layout-and-parser-fixes.md`](/quest/m4/native-ffi-layout-and-parser-fixes.md)), or duplicating PR `#46`'s contract-pattern (`KD-007`/`KD-008`) and `builtin #` fixes.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ fail closed at the prover foreign-axiom boundary (`foreign.rt`), the C-ABI adapter boundary (`adapters/src/code.rt`), and the hosted linker symbol table (`hosted/src/boundary.rt`), requiring an explicit `#[opaque_pointer]` opt-in for pointer-as-handle imports (rejected: relying on `THREAT_MODEL_DETAILS.md` prose warnings; banning all raw pointers in `extern "C"` blocks, which would block legitimate opaque handles; banning all enums across FFI instead of validating discriminants).

- **Require memory ownership or explicit opaque-handle opt-in on raw pointers ([`rattle/compiler/proving/prover/src/theorem/foreign.rt`](/rattle/compiler/proving/prover/src/theorem/foreign.rt#L156-L176)):**
  - Today `foreign.rt::refusal` only rejects `unsafe` imports lacking a plain `requires`. Any `safe` or plain-`requires` import taking `*const T`, `*mut T`, or `NonNull<T>` with no `requires*`/`ensures*` clause silently asserts C touches no pointed-to memory (e.g., calling `memset` on `MaybeUninit::as_mut_ptr()` proves the old value is unchanged).
  - Refuse any foreign import whose signature reaches `Head::Pointer` or `LangItem::NonNull` unless it declares `requires*`/`ensures*` covering memory access OR carries an explicit `#[opaque_pointer]` annotation (recorded in the printed verdict axiom so auditors immediately see the handle-only assumption). Audit and annotate any genuinely opaque-handle imports in [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) and FFI tests.
- **Walk pointee layouts and replace the blanket `core` exemption ([`rattle/compiler/proving/prover/src/theorem/foreign.rt`](/rattle/compiler/proving/prover/src/theorem/foreign.rt#L220-L288)):**
  - Stop skipping `Head::Pointer` and `NonNull` in `reached_types` (`foreign.rt:235-236`): walk pointee types and enforce `has_a_foreign_layout`, exempting only `c_void` and explicitly marked opaque handle types.
  - Replace `check_named`'s blanket `!is_authored(data, core)` pass-through (`foreign.rt:273-286`) and `reached_types`'s `core` recursion skip (`foreign.rt:242`) with an explicit allowlist of FFI-safe `core` types (`MaybeUninit`, `ManuallyDrop`, `NonNull`, `Option<&T>`, `Option<NonNull<T>>`, `PhantomData`, plus `repr(C)`/`repr(transparent)` types with plain `ProofView`), recursing into their type arguments and fields so non-`repr(C)` types like [`core::option::IntoIter`](/rattle/library/core/src/option/iter.rt#L10-L18) are refused.
- **Validate C-to-Rattle enum discriminants and `char` scalar values in FFI adapters ([`rattle/compiler/backend/abi/ffi/adapters/src/classes.rt`](/rattle/compiler/backend/abi/ffi/adapters/src/classes.rt#L23-L68), [`rattle/compiler/backend/abi/ffi/adapters/src/code.rt`](/rattle/compiler/backend/abi/ffi/adapters/src/code.rt#L305-L320)):**
  - Today `code.rt::load` masks `bool` (`And(to, Imm(1))`) but never validates enum tags or `char` scalar ranges (it only zero-extends `char`'s 4 bytes), so stray high bits, out-of-range discriminants, surrogates (`0xD800..=0xDFFF`), or values `> 0x10FFFF` from C inject invalid MIR values into proved code.
  - Track valid discriminant ranges/sets for `#[repr(int)]` enums and valid Unicode scalar ranges for `char` crossing from foreign code into Rattle (import returns, callback parameters, and `enum`/`char` fields of small by-value structs), emitting checks in `code.rt` that trap/abort on invalid tags or non-scalar `char` values (or refusing unvalidated `enum`/`char` by-value struct fields and sparse non-exhaustive enums in `foreign.rt`).
- **Prevent silent libc symbol shadowing ([`rattle/compiler/backend/abi/ffi/hosted/src/boundary.rt`](/rattle/compiler/backend/abi/ffi/hosted/src/boundary.rt#L11-L20), [`boundary.rt`](/rattle/compiler/backend/abi/ffi/hosted/src/boundary.rt#L94-L112)):**
  - Today `LIBC` reserves only 8 symbol names (`exit`, `mprotect`, `pthread_*`, `main`), allowing `#[unsafe(no_mangle)] pub extern "C" fn write(...)` or `malloc`/`close`/`read` to silently interpose on libc inside a hosted executable.
  - Refuse any Rattle export whose symbol collides with an imported symbol in the image's dynamic/static symbol table or with reserved libc/POSIX runtime symbols (requiring an explicit opt-in attribute if deliberate interposition is ever needed).
- **Verification & bootstrap:**
  - Add negative prover/adapter/linker tests covering: raw-pointer import without `requires*` or `#[opaque_pointer]`, `*mut UnannotatedStruct`, `core::option::IntoIter<bool>`, C returning an out-of-range `#[repr(u8)]` enum tag or invalid `char` (`0x110000` / `0xD800`, verifying deterministic trap instead of UB), and `#[unsafe(no_mangle)] fn close` refusal.
  - Update [`rattle/compiler/backend/abi/ffi/README.md`](/rattle/compiler/backend/abi/ffi/README.md) and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` soundness quest (PR `#46`)
- [Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - open PR `#30` adds `#[repr(C)]` enums and `#[repr(packed)]` layouts

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running hosted FFI adapter tests, and proving `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
