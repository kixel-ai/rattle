# [S] Wire recursion-audit, stack_test, and rattle_format --check

## Goal

Adopt `kixel-ai/rattle`'s own buried static assurance and hygiene tools internally with zero `rattle/build/rattle` rebuild: gate `antt/tools/recursion-audit` and `//compiler/cli/tests/recursion/...` (`stack_test`) in [`quest.toml`](/quest.toml), extend `stack_test` to `//compiler/cli/verified`, `//tools/tracer`, and `//tools/stack-depth`, add proved `--check` and `--stdout` modes to `rattle_format`, and wire path-scoped/opt-in AnTT deep-audit recipes (`audit-comparisons`, `audit-read-back`, `recheck.toml`).

Non-goals: rebuilding `rattle/build/rattle` or changing compiler/logic code, adding `Guarantee.antt` files to bare `#[unconfined]` CLIs (`tools/format/cli`, `tools/tracer`, `tools/stack-depth`, `examples/exprc/cli` — their `main` functions carry no `#[total]`/`#[never_panics]`/`limited_to`/IO claim, so a `Guarantee.antt` would pin only the weakest claim and protect nothing; binaries with real claims such as `//compiler/cli/verified`, `//examples/zlib/*`, and `//examples/ray_tracer/claim` already have `Guarantee.antt`), adding `KERNEL=both` or slow full-tree rechecks to default fast PR gates, formatting the entire repository in the same PR as adding `rattle_format --check`, or duplicating PR `#88`'s `--allow-fallback` CLI flip.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ adopt buried zero-bootstrap assurance gates (`recursion-audit`, `stack_test`, `rattle_format --check`, and opt-in AnTT audit configs) in a focused `[S]` `m2` quest so accidental stack blowups and AnTT recursion regressions fail closed automatically (rejected: leaving these tools unwired; bundling them with compiler CLI edits that require a full 5-stage bootstrap; adding vacuous `Guarantee.antt` files to bare `#[unconfined]` CLIs).

- **Wire AnTT `recursion-audit` and opt-in audit configs (`quest.toml`, `justfile`):**
  - Add `antt/tools/recursion-audit/audit.sh` to `[tests.antt-tests]` in [`quest.toml`](/quest.toml#L13-L43) (already run on `antt/devloop.sh --landing`; cheap LLVM-IR call-graph recursion & stack-budget guard across 11 AnTT crates).
  - Add explicit opt-in or path-scoped recipes (e.g., `just` targets or `quest.toml` `pr`/opt-in checks keeping memory bounded per the [devloop lane limits](/antt/docs/layout.md#L148-L153)) for `antt/tools/cfg/audit-comparisons.toml` (`--cfg=antt_audit_comparisons`), `audit-read-back.toml` (`--cfg=antt_audit_read_back`), and `recheck.toml` (`--cfg=antt_recheck`) so kernel/refiner/values edits have a one-command audit workflow.
- **Wire `stack_test` and expand coverage ([`rattle/compiler/cli/tests/recursion/BUILD.bazel`](/rattle/compiler/cli/tests/recursion/BUILD.bazel), [`quest.toml`](/quest.toml)):**
  - Add `bazel test //compiler/cli/tests/recursion/...` to `[tests.rattle-proofs]` in [`quest.toml`](/quest.toml#L189-L191) (runs fast alongside `//compiler:proved` and `//compiler:verdicts`).
  - Add `stack_test` targets (with checked-in recursion allowlists and explicit stack budgets) in `rattle/compiler/cli/tests/recursion/BUILD.bazel` for `//compiler/cli/verified`, `//tools/tracer`, and `//tools/stack-depth` alongside existing `format_test` and `rattle_test`.
  - Evaluate whether [`rattle/compiler/cli/rattle/BUILD.bazel`](/rattle/compiler/cli/rattle/BUILD.bazel#L8-L21) builds cleanly with `fallback = False` (or document any intentional O3 declines for coordination with PR `#88`'s `--allow-fallback` flip).
- **Add proved `--check` and `--stdout` modes to `rattle_format` ([`rattle/tools/format/cli/src/main.rt`](/rattle/tools/format/cli/src/main.rt)):**
  - Extend `rattle_format` CLI argument parsing (`main.rt:20-26`, which currently rejects all `--*` flags) to support `--check` (exits non-zero without rewriting files when any input differs from `format::format(&source)`, reporting offending paths to stderr), `--stdout` (writes formatted output for a single file to stdout), and `--` end-of-options separator, while preserving `rattle/tools/format/specs/Formatting.antt`'s `IsReformatted` proof and `stack_test` budget.
  - Add unit/CLI tests for `--check` (clean vs unformatted file), `--stdout`, and invalid flags, and document `rattle_format --check`, `tools/tracer` (`probes/{compiler,heap}.txt`), and `antt/tools/tidy/tidy.py` in `rattle/tools/README.md` (or each tool's README).
- **Verification:**
  - Run `quest test` (`quest-check`, `antt-tests` including `recursion-audit`) and on `x86_64-linux` explicitly invoke the `manual`-tagged proved verdict targets alongside the non-manual tests:
    - `bazel test //compiler/cli/tests/recursion/... //tools/format/... //tools/format/cli:rattle_format_verdict_test //tools/stack-depth:stack_depth_verdict_test //tools/tracer:tracer_verdict_test //compiler:proved //compiler:verdicts`
    - (Note: [`rattle/tools/format/cli/BUILD.bazel`](/rattle/tools/format/cli/BUILD.bazel#L33-L37) and [`rattle/tools/stack-depth/BUILD.bazel`](/rattle/tools/stack-depth/BUILD.bazel#L49-L53) tag `rattle_format_verdict_test` and `stack_depth_verdict_test` as `manual`, so wildcards like `//tools/format/...` skip them unless named explicitly or reached via `//compiler:proved`.)
  - Confirm zero new axioms and zero `rattle/build/rattle` rebuild.

## Related

- [Bound antt/devloop.sh lane concurrency, memory, and worktree cache growth](https://github.com/kixel-ai/rattle/pull/73) - merged PR `#73` bounds AnTT devloop lane concurrency, memory, and worktree cache growth
- [Fix antt/devloop.sh fail-open lane limit, pruning races, and cgroup/end-to-end verification](/quest/m1/fix-antt-devloop-fail-open-and-races.md) - fixes PR `#73`'s fail-open and race bugs in `antt/devloop.sh`
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - PR `#62` also updates `quest.toml` memory/concurrency settings
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - flips optimization fallback to opt-in `--allow-fallback`
- [Make AnTT CLI, antt-project.json, and antt-core independent rechecker fail closed](/quest/m2/antt-fail-closed-cli-config-and-rechecker.md) - hardens `recheck.sh`

## Hosts

- linux
- x86_64 - runs `stack_test`, `rattle_format_verdict_test`, `stack_depth_verdict_test`, `tracer_verdict_test`, and `recursion-audit`
