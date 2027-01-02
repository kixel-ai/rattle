# [S] Port high-ROI compiler, O3 simplify, expand, and lazy CLI wins

## Goal

Land four small, diff-verified, zero-axiom Apache-2.0 community improvements to Rattle's compiler, O3 backend, `expand` frontend, and CLI: (1) cut x86 emit peak RSS by 21%–50% (`LONGEST_ITEM` `80 → 15`), (2) decode CLI dependency `.rti` interfaces lazily in `interface` and `shims` while preserving damaged-interface error reporting, (3) fix two live O3 `simplify` SSA bugs that silently drop loop optimizations, and (4) fix `expand` `concat!` raw-identifier/float spelling.

Non-goals: adding non-x86-64 ISA backends inside `rattle/compiler/backend`, adding `--target` / `#[cfg(target_arch)]` plumbing (owned by [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md)), weakening [`rattle/docs/THREAT_MODEL_DETAILS.md:17`](/rattle/docs/THREAT_MODEL_DETAILS.md#L17)'s no-IO `#[total]` syscall rule, re-proving parked `origin/perf` O3 codegen commits, changing `rattle/bootstrap/mounts/generate.sh` (its constant evaluation is rewritten by [`/quest/m1/harden-bootstrap-cache-races-and-nightly.md`](/quest/m1/harden-bootstrap-cache-races-and-nightly.md), which can use `xymoxy/rattle` `5c08b1c3`, Apache-2.0, as its reference for keeping underscores in names such as `DF_1_PIE`), or introducing any new axioms.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2; refined during PR `#206` review): ✅ bundle these small, proven, zero-axiom Apache-2.0 compiler wins into one `[S]` `m1` quest, dropping `sujayakar`'s `#[total]` syscall assumption (which conflicts with `THREAT_MODEL_DETAILS.md:17` because `sync`/`ftruncate`/`dup2` can block on NFS/FUSE) and moving `xymoxy/rattle`'s `690c9855` `#[cfg]` port into [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md) where target selection lives.

- **Lower x86 emit peak RSS ([`rattle/compiler/backend/codegen/optimizing/emit/src/encode.rt:26`](/rattle/compiler/backend/codegen/optimizing/emit/src/encode.rt#L26)):**
  - Port [`anthropics/rattle#1628`](https://github.com/anthropics/rattle/pull/1628) (Apache-2.0): reduce `LONGEST_ITEM` from `80` to `15` (every x86-64 encoded item is ≤15 bytes, preserving the +1 end scratch slot), cutting emission scratch buffer allocation by 81.25% and peak RSS by 20.8%–49.9%. Verify `emit` proofs pass cleanly with zero new axioms.
- **Lazy CLI `.rti` decoding with fail-closed damage checks ([`rattle/compiler/cli/src/steps.rt:32`](/rattle/compiler/cli/src/steps.rt#L32)):**
  - Port `openrattleorg/rattle#8951` commit `d49c672a` (Apache-2.0): switch `steps.rt` lines 32 and 176 (`interface` without `--codegen-output`, and `shims`; `mir` already decodes lazily via `open_for_linking`) from eager `open()` to `open_lazily()` (~1s saved per invocation on `core`).
  - **Preserve damaged-interface reporting:** because eager `open()` runs `interface.rebuilt(pool)` and reports `disk::damaged(path)`, add a damage flag that the lazy path of [`rattle/compiler/types/src/library/packed.rt`](/rattle/compiler/types/src/library/packed.rt) sets when an item fails to decode (today `or_stand_in` replaces it silently), and check it after use. Don't call `rebuilt` there, since it decodes every item and gives back the saving. Fail loud naming the damaged `.rti` path instead of continuing with stand-in items, and update the doc comment of `open_lazily`, which limits it to steps that lead to no verdict. Add a negative test confirming a corrupted dependency `.rti` is still rejected with `disk::damaged`.
- **Fix two live O3 `simplify` loop-drop bugs ([`rattle/compiler/backend/codegen/optimizing/passes/simplify/src/steps/runs.rt:88`](/rattle/compiler/backend/codegen/optimizing/passes/simplify/src/steps/runs.rt#L88), [`rattle/compiler/backend/codegen/optimizing/passes/simplify/src/motion/versions/abreast.rt:573`](/rattle/compiler/backend/codegen/optimizing/passes/simplify/src/motion/versions/abreast.rt#L573)):**
  - Port `openrattleorg/rattle#8951` commits `d9771576` (`split_runs` placed `room = len - base` after closing phi moves) and `4c154c87` (`reads_first` truncated scan at `MAX_ROWS = 24`), both of which cause SSA validation to reject and silently drop all subsequent loop optimizations on affected functions.
- **Small `expand` fixes ([`rattle/compiler/syntax/expand`](/rattle/compiler/syntax/expand)):**
  - Port `xymoxy/rattle` portable commits (Apache-2.0, excluding its ARM64 backend): `8deeb162` & `e9fc0620` (`expand` `r#` raw-identifier and float-literal spelling in `concat!`).
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author) in commit messages.
  - Because this touches `rattle/compiler/cli/src/steps.rt`, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux` (per [`AGENTS.md`](/AGENTS.md)), add regression tests for each fix (including the damaged `.rti` negative test), and prove `//library/{core..std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Add 32-bit BuildTarget and Host model for proven 32-bit MIR verdicts](/quest/m1/add-32bit-mir-target-and-host.md) - owns CLI target selection and `#[cfg(target_arch/target_os/target_vendor)]` plumbing
- [Parallelize LTO bootstrap image build and harden bootstrap wait loops](/quest/m1/parallel-bootstrap-lto-image.md) - sibling `m1` bootstrap speedup quest

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`) and proves `//library/...`, `//compiler:proved`, and `//compiler:verdicts`
