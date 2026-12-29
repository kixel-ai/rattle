# [M] Allow concrete fixed-storage Model impls to name same-crate source types in generic Core

## Goal

Unblock zero-allocation fixed-storage certification for generic cores such as `kodecs-h264/src/dpb.rt` (`MAX_FRAMES = 16`, `moq-dev/kodecs#821`): allow an `impl Model` on a concrete fixed-storage type (used inside a generic `Core<Storage>`) to reference a concrete same-crate source-defined record/struct type (e.g., `dpb-Frame`) in its `ghost Value` and variant constructors without leaking an unusable phantom type parameter into public `Core`, with zero new axioms.

Non-goals: weakening general `Model` / `Owns` soundness or recursion checks (`UnmodeledRing`), relaxing `kodecs-h264`'s `Allows.antt` before exact-head DPB proofs pass, or changing `kodecs-h264`'s public Rust FFI shell.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#121`): ✅ plan `#121` in `m2` as a narrow type-representation / `Model` scope fix in `rattle/compiler/proving/statements/src/data/` so a concrete fixed-storage `Model` can name a same-crate concrete source type without forcing a phantom type parameter onto `Core` (rejected: leaving `kodecs-h264` DPB permanently on heap `Vec`s; weakening `Allows.antt` to mask heap allocation; broad unrelated `Model` relaxations).

- **Diagnose and fix same-crate type visibility for `impl Model` (`rattle/compiler/proving/statements/src/data/`):**
  - Inspect how [`rattle/compiler/proving/statements/src/data/values.rt`](/rattle/compiler/proving/statements/src/data/values.rt#L35-L75), [`held.rt`](/rattle/compiler/proving/statements/src/data/held.rt#L16-L95), [`data.rt`](/rattle/compiler/proving/statements/src/data.rt#L1-L120), [`reading.rt`](/rattle/compiler/proving/statements/src/data/reading.rt), and [`rattle/compiler/proving/descriptions/`](/rattle/compiler/proving/descriptions/) order and scope `Values` vs `Contracts` definitions for types with `impl Model`:
    - Today a plain struct's `Values` declaration is emitted before `Contracts`, using `held::described_in` (`held.rt:18-35`) to abstract over same-crate `Model`/`Owns` types it holds, whereas a concrete `impl Model` (`Meaning::Model(description)` at `values.rt:41-44`) evaluates `member_over_types(description, "Value")` in a ghost scope that cannot cleanly name another concrete source-defined record type (`dpb-Frame`) unless threaded through a generic parameter—which leaks a phantom parameter into `Core<S>`.
  - Enable concrete `impl Model` `ghost Value` and constructor members to resolve same-crate concrete source types (`Values`/`Contracts` ordering or topological dependency emission between plain source structs and concrete `Model` impls) while preserving:
    - Acyclicity / `UnmodeledRing` refusal on true unmodeled mutual recursion (`values.rt:23-34`),
    - Exact layout and type-identity generation (`DataType`, `SourceType`, `decode`, `facts`, `ownership`) without phantom-parameter leakage into generic `Core` wrappers,
    - Full cross-crate interface export stability (`.contracts` / `.layouts`).
- **Tests & fixtures:**
  - Add a minimal self-contained fixture under `rattle/tests/prover/` (mirroring `kodecs-h264/src/dpb.rt`: a concrete source record `Frame`, a fixed-capacity `[Option<Frame>; 16]` storage struct with `impl Model` naming `Frame` without extra type parameters, and a generic `Core<S>` parameterized only on storage) proving:
    1. Both concrete-storage and generic-`Core` `Model` compile, prove, and pass `verdict` under `limited_to { no_more }` (zero heap allocation / zero heap aborts).
    2. Generated layout, `SourceType` identity, and cross-crate proof readback agree on the fixed-storage value without leaking any phantom parameter onto `Core`.
    3. Negative tests confirm genuinely cyclic unmodeled `Model` definitions and invalid type references are still refused cleanly (`Error::Unsupported(Feature::UnmodeledRing)` / resolve error).
- **Docs, bootstrap, & verification:**
  - Document same-crate concrete type references inside `impl Model` in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test` (`reference-check`, `rattle-proofs`) confirming `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Closes

- [#121](https://github.com/kixel-ai/rattle/issues/121)

## Related

- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - open PR `#55` also fixes generic/GAT type proof generation

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
