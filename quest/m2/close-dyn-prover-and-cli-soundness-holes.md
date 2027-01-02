# [M] Close unported dyn, prover, contract, and CLI soundness holes

## Goal

Close all verified compiler, prover, `antt-facade`, and CLI soundness/security defects still present on `main` (and outside open PRs `#46`, `#49`, `#110`, `#132`, `#133`): (1) `bmarti44/rattled`'s silent `dyn`/ghost/closure holes (`HO2`, `HO3`, `HO4`, `HO5`, plus auditing native-`.rt` `FE*`/`CT*` rows), (2) `0xSufi/rattle`'s four prover/facade soundness holes (`RC-72`, `RC-58`, `RC-59`, `RC-71`), (3) `rattlelang/rattle`'s copied-proof folder bypass (`#169`), unbound `spec` call triple (`#158`), and `NAME=PATH` double-`=` injection (`#145`, GHSA-8fh8-g3fx-84rx), (4) `rattle-foundation/rattle`'s silently dropped generic arguments (`#1420`), `Buf<N = 3>` misparse (`#1387`), and spaced-attribute `render.rt` bug (`#1421`), and (5) remaining upstream `anthropics/rattle` `antt-facade`/reference fixes (`#82`, `#23`, `#191`, `#1428`), each backed by negative refusal tests and zero-axiom re-proving.

Non-goals: duplicating `KD-007`/`KD-008`/named-impl/`DerefMove`/`builtin #`/`N3` (owned by [`/quest/m2/compiler-contract-and-tcb-soundness.md`](/quest/m2/compiler-contract-and-tcb-soundness.md), PR `#46`), frontend borrowck/trait-cycle/comment-lexer fixes (owned by [`/quest/m2/close-frontend-lexer-and-borrowck-soundness.md`](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md), PR `#110`), `HO8` (`drop` passing `may_dangle` to a `fn` pointer or `dyn`, owned by [`/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md`](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md)), duplicate `--env` handling (refused fail-closed by [`/quest/m2/fail-closed-rattle-cli-and-tracking.md`](/quest/m2/fail-closed-rattle-cli-and-tracking.md), PR `#133`), pure `antt/` elaborator soundness fixes (owned by [`/quest/m2/antt-barred-operators-and-soundness-wave2.md`](/quest/m2/antt-barred-operators-and-soundness-wave2.md)), or Rust-dialect (`.rs`) compatibility work.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2): ✅ close all verified unported compiler, prover, facade, and CLI soundness holes as a dedicated `[M]` `m2` quest cleanly separated from pure `antt/` soundness work and from in-flight PRs `#46`/`#110`/`#133`.

- **Silent `dyn`, ghost, and closure soundness holes (`bmarti44/rattled`, Apache-2.0):**
  - Inspect and port fixes + negative refusal fixtures from `bmarti44/rattled` `docs/known-problems.csv` for these four unported silent `HO*` rows:
    - **`HO2`**: library contract false for `dyn` whose impl overrides a ghost member.
    - **`HO3`**: library closure or `async` block with false clause or unsafe call.
    - **`HO4`**: library plain `fn` false clause via `dyn` in a trait bound.
    - **`HO5`**: `dyn` whose trait contract quantifies over all values of a hidden type.
  - Cross-check `bmarti44/rattled`'s native-`.rt` `FE*` (`FE18`–`FE20`, `FE23`, `FE24`) and `CT*` rows against our `main` + PR `#46`/`#110` and port any unclosed native holes (skipping Rust-dialect-only rows).
- **Prover & `antt-facade` soundness holes (`0xSufi/rattle`, Apache-2.0):**
  - **`RC-72`** (`f2916485`): refuse `impl Model` / `impl Owns` that add a trait bound the type itself lacks (`rattle/compiler/proving/{descriptions,statements}/src/data.rt`).
  - **`RC-58`** (`79da454f`): refuse `the-fn`, `dyn-Trait`, and `Type-ghosts` where header parameter order disagrees (`rattle/compiler/proving/descriptions/src/{claims,implicit,namesakes}.rt`).
  - **`RC-59`** (`46307a46`): withhold constant naming when its `impl` carries a sign in its header (`rattle/compiler/proving/prover/src/constants/scalars.rt`).
  - **`RC-71`** (`8b8d7d65`): refuse cross-script homoglyph/confusable import names in `rattle/compiler/antt-facade/src/replay/importing.rs`.
- **CLI, `spec`, and frontend soundness fixes (`rattlelang/rattle`, `rattle-foundation/rattle`, `anthropics/rattle`, Apache-2.0):**
  - **Copied proof folder bypass (`rattlelang#169`, `13755a03`):** update [`rattle/compiler/cli/rattle/src/inputs.rt`](/rattle/compiler/cli/rattle/src/inputs.rt) to record the proof's root directory and check relative/missing/shadowing sources so an edited copy cannot pass `verdict` against untouched original files.
  - **`spec` triple bound to own call (`rattlelang#158`, `0dfdcab3`):** update [`rattle/compiler/proving/descriptions/src/positions.rt`](/rattle/compiler/proving/descriptions/src/positions.rt) so `total_if`/`acquiring`/`releasing`/`performs_only`/`partial`/`total` in a `spec` must apply to the first `λ`'s call variable (scope-aware).
  - **`NAME=PATH` double-`=` injection (`rattlelang#145`, `a6741928`, GHSA-8fh8-g3fx-84rx):** reject a second `=` in [`rattle/compiler/cli/src/arguments.rt:760`](/rattle/compiler/cli/src/arguments.rt#L760) (`name_and_path`) and reject `=` in Bazel `specs/`/`lemmas/`/`proofs/` filenames.
  - **Dropped generic args, `Buf<N = 3>`, and spaced attributes (`rattle-foundation#1420` `661bdeb7`, `#1387` `9b1e930d`, `#1421` `25253518`):** refuse silently dropped generic arguments on `Self::<3>`, `println::<3>!()`, and `#[derive(Foo::<T>)]`; retain associated-constant names and refuse `Buf<N = 3>` cleanly; fix [`rattle/compiler/cli/src/render.rt:102`](/rattle/compiler/cli/src/render.rt#L102) `attributes_len` so `# /* comment */ [attr]` is handled properly (protecting `rattle contract-list` and diagnostics).
  - **Upstream `antt-facade` & reference fixes (`anthropics/rattle`):** `#82` ([`rattle/compiler/antt-facade/src/positions.rs:159`](/rattle/compiler/antt-facade/src/positions.rs#L159) stop `arguments()` lookup at infix operators), `#23` (parenthesized pattern binder counts in `parsed.rs`), `#191` (exclude private fns in `pub` blocks from `public_functions`), and `#1428` ([`rattle/reference/stage0/check-library.sh:15`](/rattle/reference/stage0/check-library.sh#L15) include `library/alloc`'s 13 intrinsics). *(Do not port `#114` last-wins `--env` checksum: PR `#133` rejects duplicate `--env` keys fail-closed.)*
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author) in commit messages.
  - Add negative refusal regression tests for every closed hole (`HO2`–`HO5`, `RC-58/59/71/72`, copied-proofs, `spec` own-call, double-`=`, dropped generics, `Buf<N = 3>`, spaced attributes, facade operators).
  - Because this touches `rattle/compiler/cli/**` and `rattle/reference/**`, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, plus `quest test --tier gate` (`reference-check`, `bootstrap-static`, `rattle-proofs`) with zero new axioms.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` PR (`#46`) closing `KD-007`/`KD-008`/named-impl/`DerefMove`/`N3`
- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - sibling `m2` PR (`#110`)
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - sibling `m2` CLI fail-closed PR (`#133`)
- [Close AnTT barred-operator soundness (E280) and remaining AnTT soundness rows](/quest/m2/antt-barred-operators-and-soundness-wave2.md) - sibling `m2` pure-`antt/` soundness quest
- [Close const-eval UnsafeCell/repeat, long-pattern, and borrowck/dropck soundness holes](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md) - sibling `m2` quest owning `#[may_dangle]` dropck; `bmarti44/rattled`'s `HO8` fix and fixture are references for it

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`) and proves `//library/...`, `//compiler:proved`, and `//compiler:verdicts`
- macos - verifies `bootstrap-static` stays green across `antt-facade` edits
