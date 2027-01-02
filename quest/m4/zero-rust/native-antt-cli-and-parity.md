# [M] Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate

## Goal

Implement the standalone zero-axiom, proved native-Rattle `antt` binary (`rattle/compiler/antt-cli/`) replacing [`antt-cli`](/antt/crates/antt-cli/Cargo.toml) (`3` `.rs` files, ~7.5k non-test LOC) and [`antt/crates/antt`](/antt/crates/antt/Cargo.toml) (`2` src `.rs` files + `219` test `.rs` files + `2` `third_party/smalltt` tests) — exposing `check`, `report`, `print`, `nf`, `type`, `info`, `tokens`, `fmt`, and `interface` (plus `lsp` when [`/quest/m4/zero-rust/native-antt-lsp.md`](/quest/m4/zero-rust/native-antt-lsp.md) lands), running on Rattle's proved `library/heap`, relocating shared `.antt` CLI test fixtures out of `antt/crates/antt/tests/` to `antt/tests/fixtures/`, passing 100% differential verdict/output parity against Rust `antt` across `antt/lib`, `antt/port`, `rattle/logic`, and `rattle/reference`, and benchmarking wall-clock speed and peak RSS against Rust `antt`.

Non-goals: blocking on `native-antt-lsp.md` (which wires `antt lsp` in parallel without holding up `rattle` cutover), cutting over `rattle/compiler/antt`, or deleting the Rust `antt/` Cargo workspace yet (owned by [`/quest/m4/zero-rust/wire-native-antt-into-rattle-and-drop-image.md`](/quest/m4/zero-rust/wire-native-antt-into-rattle-and-drop-image.md) and [`/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md`](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; removed `native-antt-lsp` from `## Required` so LSP never blocks compiler cutover and added shared `.antt` test-fixture relocation after PR `#247` round-2 review): ✅ build and benchmark the standalone native-Rattle `antt` CLI (`//compiler/antt-cli:antt`) side-by-side against Rust `antt` before cutting over `rattle`, routing Bazel's `--//bazel:antt` flag through the prebuilt `//:built_antt` `genrule` and keeping `native-antt-lsp` non-blocking (rejected: blocking `rattle` cutover on LSP; passing `--//bazel:antt=//compiler/antt-cli:antt` directly and causing a Bazel cycle).

- **1. CLI driver (`rattle/compiler/antt-cli/src/`):**
  - Implement fail-closed argument parsing and exit codes matching [`/quest/m2/antt-fail-closed-cli-config-and-rechecker.md`](/quest/m2/antt-fail-closed-cli-config-and-rechecker.md)'s exit-code table (including `0` clean acceptance, `1` refusal, `2` CLI/IO error, `3` resource limit, and the distinct non-zero status for checks accepted with open holes so CI never treats unfinished proofs as exit `0`) across `check`, `report`, `print`, `nf`, `type`, `info`, `tokens`, `fmt`, and `interface` (plus `lsp` once `native-antt-lsp.md` lands).
  - Wire `--process-memory` watcher (`antt-base::meter`) and `-j` / `--step-limit` / `--memory-limit` / `--arena-nodes` / `--no-cache` / `--recheck-links` / `--allow-axioms` / `--allow-native-ext`.
- **2. Full parity, pinned-verdict fixture gate, regression-suite relocation, and fail-closed perf/RSS gate:**
  - Port `antt/crates/antt/tests/fixture_gate.rs` to run the entire pinned-verdict [`antt/fixtures/`](/antt/fixtures/) corpus (~1,210 core accept, ~1,178 core reject, ~712 surface reject, plus `matches/`, `calls/`, `native/`, and `surface/libraries/`) through native `//compiler/antt-cli:antt` and `//compiler/antt-core:antt-core`, asserting 100% exact acceptance/rejection verdicts and error kinds so soundness regressions are caught mechanically after `antt/crates/` is purged.
  - Relocate shared `.antt` regression fixtures from `antt/crates/antt/tests/` (`m_types/`, `steps_bound_time/`, `trees/features/`, etc.) to `antt/tests/fixtures/cli/` so no regression cases are lost when `antt/crates/` is purged, and port key end-to-end behavioral/oracle/CLI cases (including `smalltt` scaling guards, cache/parallel/incremental oracles, exit-code/hole-status tests, `antt nf --whole --no-cache` for `Print.antt` listings, and `rattle/reference` check) into Bazel/shell tests.
  - Run a full side-by-side check of `antt/lib`, `antt/lib/reals`, `antt/lib/solver`, `antt/port/seplogic`, `antt/port/collections`, `antt/port/cubical`, `rattle/logic`, and `rattle/reference` asserting 100% identical verdicts, exit codes, and `antt nf` output vs Rust `antt`.
  - **Fail-closed performance & RSS gate before cutover:** benchmark O3 native `antt` on cold and warm checks of `antt/lib` and `rattle/logic` against **both** standalone Rust `antt` and the PGO-trained Rust `rattle` image (`rattle/bootstrap/image` + `antt.profdata.gz`). Require **cold and warm wall-clock <= 1.25×** and **peak RSS <= 1.25×** of the PGO-trained Rust baseline (aligned with `VISION.md`'s fast edit-to-proof bet); if exceeded, do **not** proceed to cutover — profile and optimize hot paths first.
- **3. Verification (cycle-free Bazel genrule):**
  - Prove `//compiler/antt-cli:antt` and `//compiler/antt-core:antt-core` (`bazel test`, `0 unproved`, `0` new axioms, non-vacuous verdict).
  - Copy the built `antt` binary to `rattle/build/antt` (or stage into `rattle/build/cargo/release/antt`) and verify `bazel test --//bazel:antt=//:built_antt //library/core/...` (using a prebuilt `genrule`, never `--//bazel:antt=//compiler/antt-cli:antt`), then pass `quest test --tier gate`.

## Required

- [Build native-Rattle antt-surface-fmt: surface antt fmt and CST printer](/quest/m4/zero-rust/native-antt-surface-fmt.md) - provides `antt fmt` and surface printing
- [Build native-Rattle antt-core: standalone zero-elaborator rechecker and built-in relocation](/quest/m4/zero-rust/native-antt-core-rechecker.md) - provides standalone `antt-core` alongside `antt`
- [Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md) - provides `report`, `info`, `tokens`, and refusal wording

## Related

- [Build native-Rattle antt-lsp: thin JSON-RPC stdio server over antt-diagnostics Analysis](/quest/m4/zero-rust/native-antt-lsp.md) - parallel non-blocking `[S]` quest wiring `antt lsp` before final Rust purge
- [Make antt CLI, project config, and independent rechecker fail closed](/quest/m2/antt-fail-closed-cli-config-and-rechecker.md) - authoritative exit-code table (including open-hole status) and CLI invariants
- [Cut over rattle/compiler/antt and bootstrap to native-Rattle AnTT, deleting antt-facade and bootstrap/image](/quest/m4/zero-rust/wire-native-antt-into-rattle-and-drop-image.md) - switches `rattle` and bootstrap onto native AnTT once this CLI parity gate passes

## Hosts

- linux
- x86_64 - proves `//compiler/antt-cli:antt` and runs full differential parity and perf/RSS benchmarks against Rust `antt`
