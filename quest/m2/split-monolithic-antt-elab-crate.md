# [M] Split monolithic antt-elab crate to cut incremental AnTT rebuild time

## Goal

Break up the monolithic [`antt/crates/antt-elab`](/antt/crates/antt-elab/Cargo.toml) crate (**306,365 non-test LOC / 635,142 total LOC** in a single Cargo compilation unit, responsible for **242–308 s** of `rustc` compile time on a 1-line edit per [`rattle/docs/bootstrap-spike.md:148-169`](/rattle/docs/bootstrap-spike.md#L148-L169) while `image` linking is only 1.2–2.5 s) into cleanly layered workspace sub-crates, so that a 1-line edit recompiles only its own crate and those above it: under a minute for report rendering and the IDE layer, which nothing else depends on once step 1 is done, and as far below today's time as the boundaries found in step 1 allow for messages, `elab`, `session`, `scope` and `matter`, preserving identical semantics, `overflow-checks = true`, `antt-appendvec` debug assertions, and Bazel `@antt_src` / `build-static.sh` builds.

Non-goals: changing AnTT elaboration semantics, cache formats, or kernel behavior, decoupling AnTT behind an IPC worker (retired in [`rattle/docs/bootstrap-spike.md:160-172`](/rattle/docs/bootstrap-spike.md#L160-L172)), or modifying `antt/kernels/{judge,proved}`.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; refined after round-1 review verified the `crate::report` ↔ `elab`/`session`/`artifact` dependency cycle): ✅ add a dedicated `[M]` `m2` crate-splitting quest targeting the #1 remaining AnTT iteration bottleneck measured by PR `#181` (242–308 s `rustc` time in monolithic `antt-elab`), explicitly breaking the `report.rs` data-type cycle first so rendering/IDE extraction actually decouples from `elab/` and `session/` (rejected: accepting 4–5 minute incremental AnTT rebuilds indefinitely; extracting `report.rs` wholesale and hitting a Cargo crate cycle).

- **1. Profile compile cost and break the `report.rs` dependency cycle first ([`antt/crates/antt-elab/src/`](/antt/crates/antt-elab/src/)):**
  - Profile `cargo build --timings` and `rustc -Z self-profile` on `antt-elab` (both release/dev-image and `--tests`) to find the highest-impact crate boundaries, above all inside `elab/`, `session/`, `scope/` and `matter/` (about 193k of the 306k non-test lines). Record which of them the import cycles between these folders allow, and the rebuild time that each would give, before moving code, respecting [`antt/docs/elaborator/crates.md`](/antt/docs/elaborator/crates.md)'s DAG.
  - **Untangle `report.rs` (~492 KB) before extracting it:** today [`artifact.rs:386`](/antt/crates/antt-elab/src/artifact.rs#L386), [`incr/reuse.rs:14`](/antt/crates/antt-elab/src/incr/reuse.rs#L14), [`session/admit.rs:56`](/antt/crates/antt-elab/src/session/admit.rs#L56), [`elab/error.rs:517`](/antt/crates/antt-elab/src/elab/error.rs#L517), and [`scope/binding.rs:216`](/antt/crates/antt-elab/src/scope/binding.rs#L216) import shared diagnostic data types (`Note`, `NoteKind`, `DeclKind`, `Signature`, `Shown`) from `crate::report`, while `report.rs` imports `crate::session` and `crate::elab`. Separate those lean shared report data types, and the wording helpers that take text alone, into a leaf crate (e.g., `antt-report-data` or into `antt-formats`/`antt-tree`) **first**, so the heavy report rendering, JSON formatting, and IDE layer (`report.rs`, `ide.rs` ~136 KB) cleanly sits *above* `elab/` and `session/` with zero cycle. [`message.rs`](/antt/crates/antt-elab/src/message.rs) (~118 KB) can't go with them: errors hold its `Part`, `Parts` and `Message`, and it holds `elab::error::ElabError` and `Limit` in turn. So it stays in one crate with `elab/error.rs` and the `matter` types that it names, and `report.rs`'s helpers that take a `Message` or a `Part` (`laid_out`, `laid_out_placing`, `laid_out_spelling`) move beside it. [`fillings.rs`](/antt/crates/antt-elab/src/fillings.rs) calls `crate::ide::said_of` and `crate::ide::is_whole`, and `elab/` uses `fillings.rs`, so move those two helpers down.
- **2. Extract the crates, from the top down:**
  - Extract **Syntax/AST/CST/Parser/Formatter/Fixity** (`token.rs`, `parse.rs`, `ast.rs`, `cst.rs`, `fixity.rs`, `fmt.rs`, `print.rs` — about 26k non-test lines) into a lower-layer crate below elaboration/session. Everything above it still recompiles after a parser or printer edit, so this shortens that rebuild only together with the next point.
  - Extract **Report rendering & IDE** (post-cycle-break `report`/`ide`) into an upper-layer crate above elaboration/session so diagnostics/LSP edits never recompile `elab/`, `artifact.rs`, or `session/`.
  - Split **`elab/`, `session/`, `scope/` and `matter/`** along the boundaries of step 1, so that an edit in one no longer recompiles the others. If a cycle makes a boundary cost more than it saves, say so with its measurement and leave that one whole.
  - **Externalize `src/tests/` (~329k LOC)** into `antt-elab/tests/` integration tests or a dedicated workspace test crate so `cargo test` after an edit to a test no longer recompiles `antt-elab` itself (keeping white-box unit tests minimal). Dev builds already skip these files, which are `#[cfg(test)]`.
- **3. Wire Bazel `@antt_src`, `build-static.sh`, `bootstrap-dev.sh`, `recursion-audit`, and `devloop.sh` cleanly:**
  - Update [`antt/Cargo.toml`](/antt/Cargo.toml), [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel), [`rattle/bootstrap/image/Cargo.toml`](/rattle/bootstrap/image/Cargo.toml), [`rattle/bootstrap/image/static/Cargo.toml`](/rattle/bootstrap/image/static/Cargo.toml), [`rattle/compiler/antt-facade/BUILD.bazel`](/rattle/compiler/antt-facade/BUILD.bazel), [`antt/tools/recursion-audit/`](/antt/tools/recursion-audit/), [`antt/devloop.sh`](/antt/devloop.sh), and [`antt/docs/elaborator/crates.md`](/antt/docs/elaborator/crates.md) for the new workspace crates.
  - Ensure `ANTT_SOURCE_STAMP` (`build.rs`) hashes every extracted crate's sources fail-closed (matching [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel)), and keep `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` across every Cargo profile and Bazel build.
- **4. Paired before/after benchmark & verification:**
  - Measure paired warm 1-line incremental rebuilds via `./bootstrap.sh --dev` (`CARGO_BUILD_JOBS=8` and `4`) editing (a) report rendering/IDE, (b) `parse.rs` / `print.rs`, and (c) `elab/` / `session/` and record wall-time + peak RSS improvements in [`rattle/docs/bootstrap-spike.md`](/rattle/docs/bootstrap-spike.md).
  - Run `antt/devloop.sh --landing`, `antt/tools/recursion-audit/audit.sh`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier gate` on `x86_64-linux` with zero new axioms.

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](https://github.com/kixel-ai/rattle/pull/45) - merged PR `#45` reworked `antt-elab`'s cache; split what it left
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - open PR `#48` edits `antt-elab`; land or coordinate cleanly before splitting
- [Fix four release-build failures in antt-elab library tests](/quest/m2/antt-elab-release-tests.md) - open PR `#82` touches `antt-elab/src/tests/`

## Hosts

- linux
- x86_64 - benchmarks incremental `./bootstrap.sh --dev` rebuilds, runs `antt/devloop.sh --landing`, `recursion-audit`, `check-static.sh`, and `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh` across the split AnTT workspace
