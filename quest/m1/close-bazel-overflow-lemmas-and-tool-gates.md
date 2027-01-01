# [S] Close Bazel overflow-checks, lemmas_test, tool, and image-test verification gaps

## Goal

Close the remaining fail-open build/gate blind spots and tool validation bugs found in our repo-wide audit: restore `-Coverflow-checks=on` on `num-bigint` and `CARGO_ENCODED_RUSTFLAGS` stamping in `@antt_src`, close three bypasses in `rattle/compiler/lemmas_test.sh`, gate trusted `//bootstrap/image:{memory_test,allocator_test}` and missing `//tools/{format,float-constants,frames,tracer}` / `quest.toml` targets, and fix `tools/stack-depth` accepting zero cycle bounds.

Non-goals: duplicating [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) (expanding `[tests.antt-tests]` to `devloop.sh --landing` and gating `//compiler:runs` / `//tests/{prover,unproved,rules,config}/...`), [`/quest/m1/fix-bazel-portability-threads-processor-and-notes.md`](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md), or [`/quest/m2/fail-closed-bazel-and-compiler-stamps.md`](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) (`proves_on_build = False`).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ close `@antt_src`'s silent `num-bigint` overflow-checks drop, `lemmas_test.sh`'s opacity/crate-name/sandbox holes, `tools/stack-depth`'s `0`-bound erasure bug, and the unexecuted `bootstrap/image` + `tools/*` gates in one zero-bootstrap `[S]` `m1` quest (rejected: tolerating wrapping arithmetic in `num-bigint` inside Bazel's `antt-judge` build or leaving trusted `memory.rs`/`allocator.rs` tests permanently unexecuted).

- **Restore `-Coverflow-checks=on` and `CARGO_ENCODED_RUSTFLAGS` in `@antt_src` ([`rattle/bazel/antt_src.bzl:39`](/rattle/bazel/antt_src.bzl#L39), [`rattle/bazel/antt.BUILD.bazel:162`](/rattle/bazel/antt.BUILD.bazel#L162)):**
  - Add `"-Coverflow-checks=on"` to `_call()` in `rattle/bazel/antt_src.bzl:39` so third-party crates compiled into `@antt_src//:antt`—especially `num-bigint`, a direct dependency of `antt-judge` and `antt-native`—match Cargo's workspace `[profile.release] overflow-checks = true` mandated by [`AGENTS.md`](/AGENTS.md).
  - Pass the exact `0x1f`-joined `RUSTC_FLAGS` / `FLAGS` as `CARGO_ENCODED_RUSTFLAGS` to `antt_elab_build_script` in `rattle/bazel/antt.BUILD.bazel:162` (instead of `""`), so `@antt_src//:antt` computes the same `ANTT_SOURCE_STAMP` as Cargo builds and invalidates when `rattle/bazel/rust.bzl` changes.
- **Close three bypasses in `rattle/compiler/lemmas_test.sh` ([`rattle/compiler/lemmas_test.sh:10-29`](/rattle/compiler/lemmas_test.sh#L10-L29), [`rattle/compiler/BUILD.bazel:489-817`](/rattle/compiler/BUILD.bazel#L489-L817)):**
  - Replace the narrow `\bAnttMayPanic( :| =|[,}].* as )|as AnttMayPanic` regex (which is bypassed by parameterized or universe-polymorphic definitions like `pub AnttMayPanic {𝓁} : Type 0`) with a fail-closed check rejecting any `\bAnttMayPanic\b` definition/alias/mention outside an explicit allowlist (`rattle/compiler/antt/specs/Panics.antt` and valid `from Rattle.antt.specs.Panics use AnttMayPanic` / `panics_only_if { AnttMayPanic }` uses).
  - Extract crate names specifically from `rattle_library`/`rattle_binary` rules rather than grabbing the first `name = "..."` of any rule (which misreads `rattle/compiler/cli/source-hash/BUILD.bazel` as `source` instead of `compiler_source`).
  - Add a completeness check (or Bazel-generated manifest covering `//compiler/...` and `//tools/...`) so newly added crates and existing `//tools/{float-constants,frames}` cannot be silently omitted from `lemmas_test`'s sandbox `data` list.
- **Gate trusted `//bootstrap/image` tests, missing `//tools/*` targets, and PR-tier / `quest.toml` path gaps ([`scripts/rattle-proofs.sh:94-95,121-128,530-546,590-612`](/scripts/rattle-proofs.sh#L530-L612), [`quest.toml:113-146,170-194`](/quest.toml#L113-L146)):**
  - Add `//bootstrap/image:memory_test` and `//bootstrap/image:allocator_test` to `full_gate_targets` and run them in PR tier whenever `rattle/bootstrap/image/*` changes.
  - In `scripts/rattle-proofs.sh:606-612`: add `//tools/format/cli:rattle_format_verdict_test` and `//tools/format/tests:format_tests_run` to the `format)` arm; add `float-constants)` and `frames)` arms; add `//tools/float-constants:float_constants`, `//tools/float-constants/tests:listed_test`, and `//tools/frames/cli:frames` to `full_gate_targets` / `//compiler:verdicts`.
  - Fix PR-tier compiler package selection (`scripts/rattle-proofs.sh:590-603`): build `$pkg:all` when `kind('.*_test', $pkg/...)` is empty (covering `tables/listings`, `source-hash`, `logic-hashes`), trigger `//compiler:lemmas_test` whenever any `*/specs/*` or `*/lemmas/*` file changes, and special-case root `rattle/compiler/{BUILD.bazel,lemmas_test.sh}` so edits don't explode into `//compiler/...`.
  - In `quest.toml`: add `x86-model/**` (with the standard lean/run/demo/examples excludes), `rattle/third_party/**`, and `antt/{crates/**,kernels/**,Cargo.*}` to `[tests.reference-check].paths` (pruning redundant subpaths already under `rattle/compiler/**`, `rattle/library/**`, `rattle/bootstrap/**`), and add `rattle/REPO.bazel`, `rattle/tools/float-constants/**`, and `rattle/tools/frames/**` to `[tests.rattle-proofs].paths` so edits touching only those tools actually trigger `scripts/rattle-proofs.sh`.
- **Fix `tools/stack-depth` zero cycle bound & add `tools/tracer` behavioral test ([`rattle/tools/stack-depth/src/main.rt:134-151`](/rattle/tools/stack-depth/src/main.rt#L134-L151), [`rattle/tools/stack-depth/src/depth.rt:43-46`](/rattle/tools/stack-depth/src/depth.rt#L43-L46), [`rattle/tools/tracer/BUILD.bazel`](/rattle/tools/tracer/BUILD.bazel)):**
  - Reject `count == 0`, duplicate cycle entries, empty cycles, whitespace-only-line errors (skip blank lines cleanly), and duplicate function names within a cycle in `stack-depth`'s `parse_list()`, with regression tests under `rattle/tools/stack-depth/tests/`.
  - Add an end-to-end behavioral `sh_test` for `//tools/tracer` exercising `instrument` + `report`/`json` on a tiny fixture binary and validating `probes/{compiler,heap}.txt` syntax.
- **Verification:**
  - Run `bazel test //bootstrap/image:memory_test //bootstrap/image:allocator_test //compiler:lemmas_test //tools/stack-depth/... //tools/float-constants/... //tools/frames/... //tools/tracer/... //tools/format/...` and verify `quest test --tier pr`.
  - Add negative tests proving `lemmas_test.sh` rejects parameterized `AnttMayPanic {𝓁} = Unit {0}` and `source-hash` lemma imports, and `stack-depth` rejects `0 fn_a fn_b` and duplicate cycle entries.

## Related

- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - sibling `m1` verification gate quest
- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - sibling `m1` Bazel/gate quest
- [Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability](/quest/m1/harden-bootstrap-cache-races-and-nightly.md) - companion `m1` build/bootstrap audit quest

## Hosts

- linux
- x86_64 - runs Bazel tool/image/lemmas tests and `quest test --tier pr`
