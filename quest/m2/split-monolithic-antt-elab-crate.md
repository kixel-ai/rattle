# [M] Split monolithic antt-elab crate to cut incremental AnTT rebuild time

## Goal

Break up the monolithic [`antt/crates/antt-elab`](/antt/crates/antt-elab/Cargo.toml) crate (**306,365 non-test LOC / 635,142 total LOC** in a single Cargo compilation unit, responsible for **242–308 s** of `rustc` compile time on a 1-line edit per [`rattle/docs/bootstrap-spike.md:148-169`](/rattle/docs/bootstrap-spike.md#L148-L169) while `image` linking is only 1.2–2.5 s) into cleanly layered workspace sub-crates and external integration test crates so 1-line edits to AnTT parser, printer, cache/session, reporting, or elaborator code recompile in under a minute, preserving identical semantics, `overflow-checks = true`, `antt-appendvec` debug assertions, and Bazel `@antt_src` / `build-static.sh` builds.

Non-goals: changing AnTT elaboration semantics, cache formats, or kernel behavior, decoupling AnTT behind an IPC worker (retired in [`rattle/docs/bootstrap-spike.md:160-172`](/rattle/docs/bootstrap-spike.md#L160-L172)), or modifying `antt/kernels/{judge,proved}`.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ add a dedicated `[M]` `m2` crate-splitting quest targeting the #1 remaining AnTT iteration bottleneck measured by PR `#181` (242–308 s `rustc` time in monolithic `antt-elab`) so 1-line AnTT edits match [`VISION.md`](/VISION.md)'s fast edit-to-proof turnaround goal (rejected: accepting 4–5 minute incremental AnTT rebuilds indefinitely; re-introducing an IPC worker protocol).

- **1. Measure per-module compile cost and isolate natural seams in [`antt/crates/antt-elab/src/`](/antt/crates/antt-elab/src/):**
  - Profile `cargo build --timings` and `rustc -Z self-profile` on `antt-elab` (both release/dev-image and `--tests`) to confirm exact crate boundaries that minimize cross-crate re-compilation on typical edits and respect [`antt/docs/elaborator/crates.md`](/antt/docs/elaborator/crates.md)'s dependency DAG.
  - Extract clean, self-contained workspace crates out of `antt-elab` (starting with the largest decoupled leaves and bottom layers):
    - **Syntax/AST/CST/Parser/Formatter/Fixity** (`token.rs`, `parse.rs`, `ast.rs`, `cst.rs`, `fixity.rs`, `fmt.rs`, `print.rs` — ~100k+ LOC of surface-syntax code that rarely changes during cache/session/elaborator edits).
    - **Reporting & IDE/diagnostics** (`report.rs` ~492 KB, `ide.rs` ~136 KB, `message.rs` ~118 KB — sits *above* elaboration/session so edits to diagnostics/LSP never recompile `elab/`, `artifact.rs`, or `session/`).
    - **Externalize `src/tests/` (~329k LOC!)** into `antt-elab/tests/` or a dedicated workspace test crate so `cargo test --lib` and dev builds never drag 329k LOC of test fixtures through `antt-elab` compilation (keeping any white-box unit tests minimal and fast).
- **2. Wire Bazel `@antt_src`, `build-static.sh`, `bootstrap-dev.sh`, `recursion-audit`, and `devloop.sh` cleanly:**
  - Update [`antt/Cargo.toml`](/antt/Cargo.toml), [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel), [`rattle/bootstrap/image/Cargo.toml`](/rattle/bootstrap/image/Cargo.toml), [`rattle/bootstrap/image/static/Cargo.toml`](/rattle/bootstrap/image/static/Cargo.toml), [`rattle/compiler/antt-facade/BUILD.bazel`](/rattle/compiler/antt-facade/BUILD.bazel), [`antt/tools/recursion-audit/`](/antt/tools/recursion-audit/), [`antt/devloop.sh`](/antt/devloop.sh), and [`antt/docs/elaborator/crates.md`](/antt/docs/elaborator/crates.md) for the new workspace crates.
  - Ensure `ANTT_SOURCE_STAMP` (`build.rs`) hashes every extracted crate's sources fail-closed (matching [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel)), and keep `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` across every Cargo profile and Bazel build.
- **3. Paired before/after benchmark & verification:**
  - Measure paired warm 1-line incremental rebuilds via `./bootstrap.sh --dev` (`CARGO_BUILD_JOBS=8` and `4`) editing (a) `report.rs` / diagnostics, (b) `parse.rs` / `print.rs`, and (c) `elab/` / `session/` and record wall-time + peak RSS improvements in [`rattle/docs/bootstrap-spike.md`](/rattle/docs/bootstrap-spike.md).
  - Run `antt/devloop.sh --landing`, `antt/tools/recursion-audit/audit.sh`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier gate` on `x86_64-linux` with zero new axioms.

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - open PR `#45` edits `antt-elab`; land or coordinate cleanly before splitting
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - open PR `#48` edits `antt-elab`; land or coordinate cleanly before splitting
- [Fix four release-build failures in antt-elab library tests](/quest/m2/antt-elab-release-tests.md) - open PR `#82` touches `antt-elab/src/tests/`

## Hosts

- linux
- x86_64 - benchmarks incremental `./bootstrap.sh --dev` rebuilds, runs `antt/devloop.sh --landing`, `recursion-audit`, `check-static.sh`, and `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh` across the split AnTT workspace
