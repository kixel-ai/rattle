# [M] Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules

## Goal

Eliminate silent stale-compiler and skipped-proof builds outside `quest.toml` by adding `rattle version` and expanding `SOURCE_HASH` to cover Rust/AnTT/`antt-facade` sources, making `//:bootstrapped` fail closed on stale `rattle/build/rattle`, fixing `checked.bzl` and `dev.bzl` staleness bugs, removing `proves_on_build = False` so `NAME.tests` proofs and `rattle typing` are never silently skipped, requiring explicit `proved = False` on `rattle_join`, and isolating bootstrap script workspaces from shared `build/` clobbering.

Non-goals: replacing the 5-stage `stage4 == stage5` landing bootstrap or building a 2-stage dev driver (tracked in [`/quest/m2/spike-decouple-antt-and-fast-bootstrap.md`](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md)), or duplicating [`/quest/m1/fast-quest-gates-and-shared-rattle-cache.md`](/quest/m1/fast-quest-gates-and-shared-rattle-cache.md)'s `quest.toml` Cargo/Bazel deduplication and opt-in `RATTLE_COMPILER_CACHE`.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ enforce compiler/AnTT freshness mechanically inside `SOURCE_HASH` and `//:bootstrapped`, remove `proves_on_build = False` in favor of explicit `--output_groups=code`, run `rattle typing` for `theorem_test` on `.tests`, require `proved = False` on `rattle_join`, and isolate bootstrap workspaces (rejected: relying on `AGENTS.md` prose or `quest.toml`'s 40-line `strings -a` scraper; keeping `proves_on_build = False` while patching only `theorem_test`; leaving `rattle_join` silently unproved).

- **Complete `SOURCE_HASH`, `rattle version`, and fail-closed `//:bootstrapped` ([`rattle/compiler/cli/defs.bzl`](/rattle/compiler/cli/defs.bzl#L14), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L76-L82), [`rattle/compiler/cli/src/header.rt`](/rattle/compiler/cli/src/header.rt#L51), [`rattle/BUILD.bazel`](/rattle/BUILD.bazel#L5-L12)):**
  - Today `SOURCE_HASH` hashes only `.rt` files (omitting `rattle/compiler/antt-facade/**/*.rs`, `antt/{crates,kernels}/**/*.rs`, and compiler `.rs` files), so `header::check` accepts stale `.contracts`/`.theorem`/`.rti`/`.rto` after AnTT/facade edits; and `//:bootstrapped` copies `build/rattle` blindly without checking freshness.
  - Expand `SOURCE_HASH` (or stamp a paired `(compiler_hash, antt_facade_hash)` in `file_header::Header`) to include `rattle/compiler/antt-facade/**/*.rs`, `antt/{crates,kernels}/**/*.rs`, `antt/Cargo.lock`, and compiler `.rs` files, aligned with `steps.sh`.
  - Add a `rattle version` CLI subcommand printing canonical `(compiler_source_hash, antt_source_hash, stated_logic_hash)` (simplifying `quest.toml`'s `strings -a` + `stamp.rti` check once landed).
  - Have `//:bootstrapped` check `rattle version` against the checkout's expected hashes and fail closed with `./bootstrap.sh build/rattle` instructions on mismatch (providing an explicit `--//bazel:allow_stale_rattle=true` flag for intentional bisection).
- **Fix `checked.bzl` and `dev.bzl` staleness bugs ([`rattle/bazel/checked.bzl`](/rattle/bazel/checked.bzl#L10-L41), [`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl#L24-L60)):**
  - Replace hardcoded `_checked_by = "//:bootstrapped"` in `checked.bzl` with `ctx.executable._rattle` so `--//bazel:rattle=... --define checked=take` cannot silently substitute prechecked proofs keyed to a different compiler.
  - Keep `rattle/bootstrap.sh`'s seeded behavior of leaving an existing `build/rattle` intact until stage 5 atomically installs over it (so a stage-2 compile error does not destroy the developer's only working seed compiler, while `//:bootstrapped` already refuses any stale binary loudly).
  - In `dev.bzl`, place `"$@"` **after** `{common}` (or reject conflicting flags) so user overrides like `--max-type-depth` or `--max-proof-steps` are not silently overwritten, and key `$state/stamp` on `(rattle binary hash, logic.hashes, axioms, limits)`.
- **Eliminate silent proof skips in Bazel rules ([`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L196-L331), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L253-L280), [`rattle/tests/defs.bzl`](/rattle/tests/defs.bzl#L85-L88)):**
  - Remove `proves_on_build = False` from `rattle_library` and compiler `BUILD.bazel` files (using Bazel's existing `--output_groups=code` whenever unproved code-only compilation is desired). Today `NAME.tests` inherits `proves_on_build = False`, causing `theorem_test` and `//compiler:verdicts` to silently skip `NAME.tests` proofs for every compiler crate, and `bazel build //compiler/...` to exit 0 with zero proofs run.
  - Fix `prove_crate` / `_theorem_test_impl` so `NAME.tests` runs `rattle typing` whenever targeted by `theorem_test` (today `is_shared = not (is_program or ctx.attr.keeps_tests)` skips `typing` completely for every `theorem_test(crate = ":*_tests.tests")` paired with `rattle_test(..., proved = False)`).
  - Require explicit `proved = False` on `rattle_join` ([`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L515-L517)), failing if omitted or `True`, and remove `_check_axioms`'s automatic exemption of `crate_name(ctx)` ([`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L277-L282)) when the binary crate itself links `cc_deps` or `rust_deps`.
- **Isolate bootstrap script workspaces & replace `BUILD.bazel` `sed` scraping ([`rattle/bootstrap/export-compiler-mir.sh`](/rattle/bootstrap/export-compiler-mir.sh#L15-L31), [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh#L36-L52), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L9-L32)):**
  - Generate sources inside `$work` in `export-compiler-mir.sh` instead of mutating shared `build/`, verify `antt --version` matches `../antt`'s source hash, and give each `build-static.sh` invocation an isolated staging workspace (never overwriting shared `build/cargo/static/antt.shims`).
  - Replace `steps.sh`'s regex `sed` scraping of `BUILD.bazel` (`dependencies()`, `root()`) with a checked-in crate-graph manifest validated against Bazel in `reference-check` / `check-steps.sh`, and preserve `crate_features`/`crate_env`/`crate_edition`/`debug_assertions` in `step()`.
- **Verification & bootstrap:**
  - Verify negative cases: editing a single `.rs` file in `antt/` or `antt-facade/` causes `//:bootstrapped` to fail loudly with the stale-compiler error; `rattle_join` without `proved = False` fails at analysis; `theorem_test` on a broken `.tests` crate fails both `theorem` and `typing`; parallel `export-compiler-mir.sh` and `build-static.sh` runs do not clobber each other; and `bootstrap-static` passes on Linux and macOS.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Eliminate redundant Cargo/AnTT builds in quest.toml and share build/rattle across worktrees](/quest/m1/fast-quest-gates-and-shared-rattle-cache.md) - open PR `#76` adds `hash_image` and `build-static.sh` isolation in `m1`; once this quest lands, `quest.toml`'s `strings -a` + `stamp.rti` check is undercut and simplifies directly to `rattle version`
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - sibling CLI fail-closed quest
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also edits `steps.sh` and `build-static.sh`
- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) - open PR `#81` explores fast 2-stage dev rebuilds over the same bootstrap scripts

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
- macos - verifies `build-static.sh` / `check-static.sh` isolated workspace portability
