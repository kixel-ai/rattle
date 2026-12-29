# [S] Expose rattle interpret --unreliable and opt-in Bazel --notes forwarding

## Goal

Expose deterministic SplitMix64 IO/syscall fault injection via `rattle interpret --unreliable` (and optional `seed`/`unreliable` parameters on `interpreter_test`), and expose opt-in `--notes` forwarding in `rattle/bazel/rules.bzl` for diagnosing O3 retries/fallbacks without altering proved build semantics or MIR/object/verdict outputs.

Non-goals: enabling `--unreliable` outside `Step::Interpret`, turning `--notes` on by default or changing default Bazel action caches when disabled, or altering MIR, object, or verdict output bytes.

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#94`): ✅ split `https://github.com/kixel-ai/rattle/issues/94`'s CLI and Bazel diagnostic flags into this focused `[S]` `m2` quest.

- **Wire `rattle interpret --unreliable` and `interpreter_test` attributes:**
  - [`rattle/compiler/interpreter/src/run.rt`](/rattle/compiler/interpreter/src/run.rt#L24-L25) & [`#L43`](/rattle/compiler/interpreter/src/run.rt#L43) and `falls_short` in [`rattle/compiler/interpreter/src/machine/world.rt`](/rattle/compiler/interpreter/src/machine/world.rt#L95-L100) already implement deterministic fault injection seeded by `options.seed`, while [`rattle/compiler/cli/rattle/src/interpret.rt`](/rattle/compiler/cli/rattle/src/interpret.rt#L56-L61) sets `options.seed` but never sets `options.is_unreliable`.
  - Add `--unreliable` to [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L357-L359) using the exact same `Step::Interpret`-only guard as `--seed` so proved compilation and proving modes refuse it fail-closed, and pass `options.is_unreliable` in `interpret.rt`.
  - Add optional `seed` and `unreliable` attributes to `interpreter_test` in [`rattle/tests/defs.bzl`](/rattle/tests/defs.bzl#L59-L82).
- **Expose opt-in `--notes` forwarding in Bazel:**
  - `--notes` is already implemented in [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L93), [`#L215`](/rattle/compiler/cli/src/arguments.rt#L215), [`#L325-L326`](/rattle/compiler/cli/src/arguments.rt#L325-L326), [`#L531-L534`](/rattle/compiler/cli/src/arguments.rt#L531-L534) and [`rattle/compiler/cli/rattle/src/notes.rt`](/rattle/compiler/cli/rattle/src/notes.rt#L12-L45) (writing only to stderr via `disk::note`, never altering MIR/object/verdict bytes), but is not forwarded by [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L174-L185) or [`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L16-L23).
  - Add an opt-in Bazel build setting/flag or attribute forwarding `--notes` to `object`/`build`/`verdict` actions while leaving default build flags and action caches untouched when disabled.
- **Verification & bootstrap:**
  - Add CLI argument tests confirming `--unreliable` is accepted for `interpret` and rejected fail-closed for non-`interpret` steps.
  - Add a deterministic `interpreter_test` with `unreliable = True` and a fixed `seed` exercising IO/syscall fault recovery, plus a test verifying `--notes` forwarding emits optimizer notes on stderr without changing compiled outputs.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- https://github.com/kixel-ai/rattle/issues/94 - parent issue (closed by [`stdlib-io-time-pipe-signal-contracts.md`](/quest/m4/stdlib-io-time-pipe-signal-contracts.md))
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - sibling `rattle` CLI flag validation work
- [Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) - sibling `rattle/bazel/` rule work
- [Complete Instant::try_now, env::try_args, pipe, Signals::try_wait, and PollFn contracts](/quest/m4/stdlib-io-time-pipe-signal-contracts.md) - sibling `m4` quest owning `## Closes` for `#94`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
