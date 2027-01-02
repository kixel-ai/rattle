# [S] Document named-struct-only ghost fields and add negative parser tests

## Goal

Keep ghost fields restricted to named fields (of a struct or an enum variant, not tuple fields) in native Rattle (per maintainer decision), explicitly document this named-fields-only restriction in [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md) and [`rattle/compiler/syntax/specs/Grammar/Items.antt`](/rattle/compiler/syntax/specs/Grammar/Items.antt), and add negative parser tests in [`rattle/compiler/syntax/tests/src/items.rt`](/rattle/compiler/syntax/tests/src/items.rt) confirming tuple-struct and tuple-variant ghost fields are rejected cleanly with clear diagnostics — with zero grammar/formatter churn and zero new axioms.

Non-goals: adding `ghost` field syntax to `tuple_field` in `Grammar/Items.antt` or `parser/fields.rt`, modifying `rattle/tools/format/`, editing `skills/` (`skills/rattle/SKILL.md` is explicitly out of scope), or deleting defensive `Fields::Tuple` branches in downstream passes (`resolve`, `proving/statements`, `proving/descriptions`, `contract_list`, `syntax/expand`).

## Plan

Decided 2027-01-01 (maintainer, `/quest-import` `#235`): ✅ keep ghost fields restricted to named fields (structs and named enum variants, excluding tuple fields), document the restriction explicitly in `rattle/docs/GUIDE.md` and `rattle/compiler/syntax/specs/Grammar/Items.antt` (without editing `skills/`), and add negative parser tests confirming tuple ghost fields are rejected cleanly (rejected: extending `tuple_field` in `Grammar/Items.antt`, `parser/fields.rt`, parser proof lemmas, and `tools/format` to accept `ghost name: { prop }` inside tuple structs — named structs already lower to positional MIR slots and cover zero-slot ghost-field testing with zero grammar/formatter churn; closing without documentation or negative tests, which leaves the grammar-vs-downstream-pass behavior undocumented).

- **Verified codebase state:**
  - [`rattle/compiler/syntax/specs/Grammar/Items.antt:115-130`](/rattle/compiler/syntax/specs/Grammar/Items.antt#L115-L130) and [`rattle/compiler/syntax/src/parser/fields.rt:53-69,96-106`](/rattle/compiler/syntax/src/parser/fields.rt#L53-L69) permit `ghost <ident>: { <antt> }` only inside `named_field` (used by both named structs and named enum variants — see [`rattle/compiler/proving/statements/README.md:400`](/rattle/compiler/proving/statements/README.md#L400) and [`rattle/compiler/proving/proof-terms/tests/examples/invariants/apart/src/lib.rt:9-10`](/rattle/compiler/proving/proof-terms/tests/examples/invariants/apart/src/lib.rt#L9-L10)), while `tuple_field` accepts only real fields.
  - Downstream passes ([`rattle/compiler/resolve/src/headers/type_definition.rt:300-303,652-684`](/rattle/compiler/resolve/src/headers/type_definition.rt#L300-L303), [`rattle/compiler/proving/statements/src/data/invariants.rt:78-91`](/rattle/compiler/proving/statements/src/data/invariants.rt#L78-L91), [`values.rt:329-340`](/rattle/compiler/proving/statements/src/data/values.rt#L329-L340), [`rattle/compiler/proving/descriptions/src/data.rt:710-715`](/rattle/compiler/proving/descriptions/src/data.rt#L710-L715), [`rattle/compiler/cli/rattle/src/contract_list/structs.rt:183-195`](/rattle/compiler/cli/rattle/src/contract_list/structs.rt#L183-L195), [`rattle/compiler/syntax/expand/src/built_in/debug.rt:65-76`](/rattle/compiler/syntax/expand/src/built_in/debug.rt#L65-L76)) tolerate `FieldKind::Ghost` across `Fields::Named | Fields::Tuple` without needing edits when the syntax rejects tuple ghost fields.
- **1. Document the named-fields-only restriction:**
  - Update [`rattle/docs/GUIDE.md:118-143`](/rattle/docs/GUIDE.md#L118-L143) (the `Even` ghost-field explanation) to state clearly that `ghost` fields are supported only on named fields of a struct or an enum variant (not tuple fields), so tuple structs/variants needing ghost invariants should use named fields.
  - Add a brief comment on `named_field` / `tuple_field` in [`rattle/compiler/syntax/specs/Grammar/Items.antt:115-123`](/rattle/compiler/syntax/specs/Grammar/Items.antt#L115-L123) documenting that `tuple_field` intentionally excludes `ghost` fields so future readers do not mistake the grammar for an oversight.
  - Do **not** edit `skills/` (`skills/rattle/SKILL.md` is untouched).
- **2. Add negative parser tests ([`rattle/compiler/syntax/tests/src/items.rt`](/rattle/compiler/syntax/tests/src/items.rt)):**
  - Add negative parser cases verifying that tuple structs and tuple variants with ghost fields (e.g. `struct S(u8, ghost g: { true });`, `struct S(ghost g: { true });`, and `enum E { V(u8, ghost g: { true }) }`) are rejected cleanly with non-empty, clear parse diagnostics and without panicking or cascading into bogus recovery errors.
  - Confirm zero changes to grammar productions, parser proofs, or `rattle/tools/format/`.
- **3. Verification:**
  - Run `bazel test //compiler/syntax/tests:syntax_tests_run` explicitly (since `quest test --tier gate` proves `syntax_tests_test` without running `//compiler:runs`) alongside `quest test --tier pr` and `quest test --tier gate` (verifying `//compiler/syntax/...`, `//compiler:proved`, and `//compiler:verdicts` remain green with zero new axioms and zero 5-stage bootstrap trigger).

## Closes

- [#235](https://github.com/kixel-ai/rattle/issues/235)

## Related

- [Native FFI layout and parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - sibling `m4` syntax/parser quest (PR `#30`; keep edits minimal and conflict-free)

## Hosts

- linux
- x86_64 - runs syntax parser tests and verifies `//compiler/syntax/...` and `//compiler:proved` via `quest test --tier gate`
