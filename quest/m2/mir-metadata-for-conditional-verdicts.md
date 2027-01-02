# [S] Allow --mir-metadata on ConditionalMir verdicts for confined pure-Rattle bodies

## Goal

Decide and (once approved) lift [PR `#54`](https://github.com/kixel-ai/rattle/pull/54)'s blanket refusal of `--mir-metadata` on `--axiom` (`ConditionalMir`) verdicts ([`rattle/compiler/cli/src/arguments.rt:556-561`](/rattle/compiler/cli/src/arguments.rt#L556-L561), [`rattle/compiler/cli/rattle/src/proved.rt:163-194`](/rattle/compiler/cli/rattle/src/proved.rt#L163-L194)) so hosted `mir2llvm` binaries that link foreign/C axioms can still receive `noalias` and `inbounds` metadata for their confined, call-free pure-Rattle functions — while continuing to refuse `--mir-opt` on `ConditionalMir` verdicts.

Non-goals: enabling `--mir-opt` on `ConditionalMir` verdicts or verdicts with `asm fn` machine code, weakening `noalias`/`inbounds` confinement rules (confined bodies cannot contain calls and therefore cannot invoke foreign functions directly), or changing `ProvedMir` metadata semantics (owned by [`/quest/m2/expand-and-prove-mir-export-metadata.md`](/quest/m2/expand-and-prove-mir-export-metadata.md)).

## Plan

- **Trust-boundary context:**
  - PR `#54` received explicit maintainer approval for its trust boundary, which currently refuses both `--mir-opt` and `--mir-metadata` whenever `--axiom` is passed (`arguments.rt:556-561`).
  - Downstream hosted `rattle2` / `snek` / `moq` / `kodecs` builds that export `ConditionalMir` (e.g., linking even one foreign shim or `extern "C"` import) currently get zero `noalias` or `inbounds` metadata even for pure inner kernels.
  - Today, `records()` in [`rattle/compiler/cli/rattle/src/metadata.rt`](/rattle/compiler/cli/rattle/src/metadata.rt#L632-L674) gates only `noalias` on `confined()`, while emitting slice `inbounds` and `offsets()` (`WithStorage`) for every `Entry::Start` function — including wrappers that call foreign imports.
  - Therefore, to keep `ConditionalMir` metadata strictly scoped to call-free pure-Rattle bodies, `ConditionalMir` must apply an **explicit call-free filter** (rejecting any function containing `Statement::Call` or `Statement::WithWitness`) before running `slices()`, `confined()`, and `offsets()`, so **neither** `noalias` **nor** `inbounds` is emitted for foreign-calling wrappers. Under that gate, any function receiving `noalias` or `inbounds` cannot invoke a foreign axiom directly, and relies only on its typed entry contract and internal layout/bounds checks (the exact assumptions `ConditionalMir` already states in `.verdict.axioms`).
- **Implementation (once the `## Waiting` decision below is settled):**
  - Narrow the `--axiom` refusal in [`rattle/compiler/cli/src/arguments.rt:556-561`](/rattle/compiler/cli/src/arguments.rt#L556-L561) to refuse `--mir-opt` on `--axiom` verdicts while permitting `--mir-metadata` (and `--mir-evidence`) on `ConditionalMir` verdicts.
  - Add an explicit call-free gate in [`rattle/compiler/cli/rattle/src/metadata.rt`](/rattle/compiler/cli/rattle/src/metadata.rt#L632-L674) when emitting metadata for `ConditionalMir` (skipping `slices()`, `confined()`, and `offsets()` for any function whose body contains `Statement::Call` or `Statement::WithWitness`), and wire `checked_slices` / `records` and atomic sidecar writing (matching `write_mir`) into `write_conditional_mir` in [`rattle/compiler/cli/rattle/src/proved.rt:163-194`](/rattle/compiler/cli/rattle/src/proved.rt#L163-L194), excluding foreign-import crossing stubs and documenting the exact conditional assumption in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md#L44) and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
  - Add regression tests in [`rattle/tests/prover/mir_metadata.sh`](/rattle/tests/prover/mir_metadata.sh) verifying that a `ConditionalMir` verdict with `--mir-metadata` emits `noalias` and `inbounds` for call-free pure-Rattle functions, emits neither `noalias` nor `inbounds` (even with `WithStorage` out-params) for a wrapper that calls a foreign import, and still refuses `--mir-opt`.
  - **Bootstrap migration gate:** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux` and pass `quest test --tier gate`.

## Waiting

- Maintainer: Should `rattle verdict --mir --axiom ...` allow `--mir-metadata` (with an explicit call-free gate so both `noalias` and `inbounds` are emitted only for functions containing no `Statement::Call` or `Statement::WithWitness`, under the verdict's existing `.verdict.axioms` assumptions) while continuing to refuse `--mir-opt`?
  - Allow `--mir-metadata` on `ConditionalMir` for call-free pure-Rattle bodies and keep refusing `--mir-opt` (Recommended) - unblocks `noalias`/`inbounds` optimization metadata for hosted `rattle2`/`snek`/`moq`/`kodecs` builds while keeping whole-program MIR rewrites off conditional verdicts and excluding all calling/foreign bodies (including wrappers with `WithStorage` out-parameters) from both `noalias` and `inbounds`
  - Keep refusing both `--mir-metadata` and `--mir-opt` on `--axiom` verdicts - preserves PR `#54`'s strictest boundary, leaving hosted `ConditionalMir` programs without `noalias`/`inbounds` metadata

## Related

- [Expand and mechanically verify MIR export metadata (indices, diverging guards, pure ops, slice noalias)](/quest/m2/expand-and-prove-mir-export-metadata.md) - sibling `m2` MIR export metadata quest

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap, `//tests/prover:mir_metadata_test`, and `quest test --tier gate`
