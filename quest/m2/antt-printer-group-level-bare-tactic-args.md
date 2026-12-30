# [M] Print group-level bare tactic arguments inside a scoped mod _ block in AnTT

## Goal

Fix AnTT's printer ([`antt/crates/antt-elab/src/print.rs`](/antt/crates/antt-elab/src/print.rs)) so a group with its own level parameter (e.g. Rattle `fn f<level l>` emitting `Witness-threads` with a bare tactic argument such as `hlevel by_shape` at group-local levels) prints valid, roundtrip-identical AnTT text inside an explicit `mod _ {l …} where` block with its scoped `use` line, unblocking `rattle theorem --trial --emit-antt` on leveled crates ([`#167`](https://github.com/kixel-ai/rattle/issues/167)) while keeping `--emit-antt` strictly fail-closed on genuinely incomplete prints.

Non-goals: weakening `--emit-antt` fail-closed refusal or omitting incomplete groups silently, bypassing the printer via `--only` exemptions, or changing Rattle's prover tactic emission ([`rattle/compiler/proving/prover/src/generated/tactics.rt:52-55`](/rattle/compiler/proving/prover/src/generated/tactics.rt#L52-L55) `rule_by_shape`) instead of fixing the printer root cause.

## Plan

Decided 2026-12-30 (maintainer, `/quest-plan` `#167`): ✅ fix AnTT's printer level-scoping in `antt/crates/antt-elab/src/print.rs` (`mod _ {l …} where` scoped `use` line) rather than working around it in Rattle's prover or loosening `--emit-antt` fail-closed refusal (rejected: working around only `rule_by_shape` in Rattle's prover, leaving every other group-level bare tactic argument broken in AnTT; skipping/dropping `#167`).

- **Root cause ([`antt/crates/antt-elab/src/print.rs:594-625,3055-3074`](/antt/crates/antt-elab/src/print.rs#L3055-L3074), [`antt/docs/printing-what-was-built.md`](/antt/docs/printing-what-was-built.md)):**
  - `Ast::write_out_what_names_pass` (`print.rs:594-625`) intentionally leaves bare tactic/pattern arguments (`pattern(g) == true`, such as `hlevel by_shape`) carrying module-level `passes`, which must be supplied by an in-scope `use` line (`printing-what-was-built.md` section 6).
  - When a `passes` level belongs to the group itself (`g.levels`) rather than the enclosing file or module block, no file-level `use` line can name that level, so `Pen::each_name_has_its_line` (`print.rs:3055-3074`, which has a `TODO` for this exact case) refuses the group with `incomplete=true` (`it uses \`by_shape\` at arguments for its module, and no \`use\` line of this print gives them here`).
- **Emit scoped `mod _ {l …} where` wrapper and normalize it in `print/net.rs`:**
  - Detect heads inside a group `g` where `!passes.is_empty() && self.p.way(item, passes).is_none()` and the missing `passes` levels are all bound by `g`'s own level parameters (without colliding with existing `mod _` / implicit-parameter rules at [`print.rs:842-855,2821-2840`](/antt/crates/antt-elab/src/print.rs#L2821-L2840)).
  - Emit that group inside a `mod _ {l …} where` block binding the group's needed level parameters (adjusting `outer` level count passed to `Pen::group` at [`print.rs:3210`](/antt/crates/antt-elab/src/print.rs#L3210) so the declaration inside does not re-bind the lifted levels) with the required scoped `use` line(s) inside the block, preserving deterministic formatting, `places` resolution agreement, and `public` visibility/joining semantics (`standing`).
  - **Read-back verification in [`antt/crates/antt-elab/src/print/net.rs:365-367`](/antt/crates/antt-elab/src/print/net.rs#L365-L367):** Today `net.rs:365-367` compares `was.len() != is.len()` on enclosing `mod _` blocks (`it stands in other \`mod _\` blocks than it was built in`) and marks any wrapped group `LeftOut` (`incomplete = true`). Record the printer's own synthesized wrapper block(s) explicitly and update `print/net.rs` to normalize **only** those recorded printer-synthesized wrapper blocks (leaving `incr/key.rs` untouched and continuing to reject any unexpected `mod _` mismatch or `mutual`/`Head::Sibling` divergence fail-closed).
  - Keep `Pen::each_name_has_its_line` strictly fail-closed for any remaining `passes` that still cannot be brought into scope by a valid `use` line (never silently dropping or mis-printing a group).
  - Update [`antt/docs/printing-what-was-built.md`](/antt/docs/printing-what-was-built.md) to document group-level `mod _ {…} where` scoping.
  - *(Coordination: if concurrent [PR `#169`](https://github.com/kixel-ai/rattle/pull/169) lands `quest/m2/print-group-level-applied-names.md` first, deduplicate against it cleanly so only one quest owns `#167`.)*
- **Fixtures & verification:**
  - Add roundtrip printer unit tests in `antt/crates/antt-elab` verifying both identical verdict and identical AST/print roundtrip for:
    1. A group-level bare tactic argument passing the group's own level parameter (`hlevel by_shape`-style).
    2. Nested/further levels (outer `mod _` level + inner group level).
    3. Multiple groups in one module sharing a base tactic/item name at distinct group-local levels.
    4. A negative fixture that genuinely lacks any legal `use` line, asserting `incomplete == true` and fail-closed refusal.
  - Run `antt/devloop.sh --landing` (including `antt-elab` printer roundtrip tests) and `quest test --tier pr` (`antt-tests`, `bootstrap-static`, `reference-check`).
  - Because `antt/crates/antt-elab` changes, rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), run `quest test --tier gate` (`rattle-proofs`), and (once [`/quest/m2/expose-print-texts-and-antt-project.md`](/quest/m2/expose-print-texts-and-antt-project.md) / PR `#126` is merged, or via a local check) confirm `bazel run //tests/programs/levels/leveled:leveled.dev -- --emit-antt .tmp/leveled` succeeds and re-elaborates cleanly.

## Closes

- [#167](https://github.com/kixel-ai/rattle/issues/167)

## Related

- [Expose session::print_texts and generated antt-project.json in rattle and dev.bzl](/quest/m2/expose-print-texts-and-antt-project.md) - open PR `#126` exposes `--emit-antt` that surfaces this printer limitation on `//tests/programs/levels/leveled`

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, seeded `./bootstrap.sh`, `rattle-proofs`, and leveled `--emit-antt` roundtrip verification
- macos - verifies `bootstrap-static` after `antt-elab` edit
