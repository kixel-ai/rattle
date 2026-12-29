# [S] Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths

## Goal

Fix five live regressions in `rattle/bazel/` and [`quest.toml`](/quest.toml) introduced by PRs `#51`, `#65`, `#74`, `#77`, and `#105` (with zero compiler bootstrap required) and add a fast static check for PR `#67`'s `antt-project.json` transitive `native-extensions` invariant: restore bare-NixOS portability (`use_default_shell_env = True` replacing `/bin/*` and hardcoded `PATH="/usr/bin:/bin"`), fix `_MOST_PROCESSORS` thread-scheduling inversion in `proofs.bzl`, forward `"processor"` from `rattle_binary` to `_conditional_binary`, stop passing `--notes` to `--baseline` actions, and close `[tests.rattle-proofs]` path-trigger gaps.

Non-goals: rebuilding `rattle/build/rattle` or changing compiler/logic `.rt`/`.antt` code, adding `rattle --no-cache` to eliminate dead `.oantt` writes (owned by [`/quest/m2/compress-proof-interfaces-and-no-cache.md`](/quest/m2/compress-proof-interfaces-and-no-cache.md)), or duplicating PR `#62`/`#76`'s `quest.toml` memory/cache work (coordinate merges cleanly).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ bundle all zero-bootstrap Bazel and `quest.toml` regression fixes from the 2026-12-29 PR audit into one `[S]` `m1` quest ahead of compiler/stdlib work so NixOS portability, thread scheduling, hosted AVX-512 verdicts, and baseline action caching are restored immediately without touching `rattle/build/rattle` (rejected: leaving bare NixOS broken under hardcoded `/bin/*`; splitting five tiny `rattle/bazel/` fixes into separate overlapping PRs).

- **Restore bare-NixOS portability (`PR #74` `842896e1a`/`e998ee7ba` & `PR #77`):**
  - Replace hardcoded `/bin/chmod`, `/bin/rm`, `/bin/cp`, `/bin/bash` and `env = {"PATH": "/usr/bin:/bin"}` in [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L186-L192), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L342), [`rattle/bazel/checked.bzl`](/rattle/bazel/checked.bzl#L33-L52), [`rattle/bazel/logic.bzl`](/rattle/bazel/logic.bzl#L49-L56), and [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L212) with plain tool names (`chmod`, `rm`, `cp`, `bash`) and `use_default_shell_env = True` (matching working [`rattle/bazel/antt.bzl`](/rattle/bazel/antt.bzl#L37)). Under `--incompatible_strict_action_env`, `use_default_shell_env = True` supplies Bazel's hermetic default `PATH` on FHS Linux/macOS and honors `--action_env=PATH` on bare NixOS where `/bin/{chmod,rm,cp,bash}` do not exist.
  - Note: coordinate with open PR `#62` (`bound-build-memory`) on `rattle/bazel/proofs.bzl` and `quest.toml`.
- **Fix prover thread-scheduling inversion and flag validation (`PR #74`, [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L36-L139)):**
  - Fix the inverted `min` -> `max` at [`proofs.bzl:128`](/rattle/bazel/proofs.bzl#L128): today 151 compiler crates with `threads = 6..8` reserve `cpu:8` on low-parallelism `contracts`/`typing` (blocking overlapping theorems on 12-core boxes), while `library/core` and `library/std` (`large = True`, default `threads = 1`) dropped from 12 threads down to 2 (`contracts`) / 5 (`theorem`) despite reserving 135% RAM to run exclusively. Restore distinct caps for `contracts`/`typing` vs `theorem`/`verdict`/`logic` so two compiler theorems overlap with contracts on 12-core hosts and exclusive `library/core`/`library/std` proofs use full available parallelism (unless capped by `//bazel:proof_threads`).
  - Collapse the redundant `if effective_threads != desired_threads` branch at [`proofs.bzl:135-138`](/rattle/bazel/proofs.bzl#L135-L138) to a single `common.add("--threads", effective_threads)`.
  - Reject `--//bazel:library_reserved_percent=0` at [`proofs.bzl:115`](/rattle/bazel/proofs.bzl#L115) (require `>= 1`, not `< 0`, so memory reservations cannot be zeroed).
  - Replace custom [`rattle/bazel/settings.bzl`](/rattle/bazel/settings.bzl) (`build_int`) with `@bazel_skylib//rules:common_settings.bzl`'s `int_flag` (already loaded for `bool_flag` at [`rattle/bazel/BUILD.bazel:4`](/rattle/bazel/BUILD.bazel#L4)).
  - Run and record the before/after measurements PR `#74` skipped: wall time for `front_logic`/`backend_logic`/`logic`, peak OS threads/RSS under default and `--//bazel:library_reserved_percent=80`, `--//bazel:proof_threads`, and `--define checked=record`.
- **Forward `"processor"` to hosted `_conditional_binary` (`PR #51`, [`rattle/bazel/rules.bzl:505`](/rattle/bazel/rules.bzl#L505)):**
  - Add `"processor"` to `_among(attributes, ["large", "logic", "processor", "proof_megabytes"])` at [`rattle/bazel/rules.bzl:505`](/rattle/bazel/rules.bzl#L505) so Bazel `rattle_binary` (and `rattle_test` harnesses) with `cc_deps`/`rust_deps` + `axioms` and `processor = "x86-64-v4+vbmi2+vnni+vpopcntdq"` forward `--processor` to `_conditional_binary` instead of failing with `Error::NeedsAvx512`.
  - Add a Bazel analysis test in [`rattle/tests/rules/`](/rattle/tests/rules/) verifying `--processor` reaches `_conditional_binary`, plus an end-to-end hosted AVX-512 `asm fn` Bazel test under [`rattle/tests/programs/assuming/`](/rattle/tests/programs/assuming/).
- **Stop forwarding `--notes` to `--baseline` actions & tighten PR `#105` tests (`PR #105`, [`rattle/bazel/rules.bzl:65,179-181`](/rattle/bazel/rules.bzl#L65)):**
  - Move `--notes` forwarding for `object` out of `_run_step` ([`rules.bzl:65`](/rattle/bazel/rules.bzl#L65)) into `_optimize` ([`rules.bzl:94-96`](/rattle/bazel/rules.bzl#L94-L96)), and return `["--baseline"]` without `notes` in `_level_options` ([`rules.bzl:179-181`](/rattle/bazel/rules.bzl#L179-L181)) so `--//bazel:notes=True` never busts baseline object/verdict caches or collides with [`/quest/m2/fail-closed-rattle-cli-and-tracking.md`](/quest/m2/fail-closed-rattle-cli-and-tracking.md).
  - Clarify [`rattle/tests/programs/recover/BUILD.bazel`](/rattle/tests/programs/recover/BUILD.bazel) (either add a `verdict_test` or set `proved = False` so its proof status is exercised rather than dead default `proved = True`), add `baseline = True` and library targets to [`rattle/tests/rules/BUILD.bazel`](/rattle/tests/rules/BUILD.bazel), assert `--notes` stderr toggling on `build` and `verdict` in [`rattle/tests/config/diagnostics.sh`](/rattle/tests/config/diagnostics.sh), and give `diagnostics_test` `size = "large"` in [`rattle/tests/config/BUILD.bazel`](/rattle/tests/config/BUILD.bazel#L259).
- **Close `[tests.rattle-proofs]` path gaps & check `antt-project.json` transitive `native-extensions` (`PR #65`, `PR #67`):**
  - Add `rattle/.bazelrc`, `rattle/BUILD.bazel`, and `rattle/tools/**` to `[tests.rattle-proofs].paths` in [`quest.toml`](/quest.toml#L128-L142) (retaining PR `#62`'s `--batch` + `--local_resources=memory=...` and PR `#76`'s `exclude`/shared caches if already merged).
  - Add a fast static check (wired into `reference-check` or `quest-check`) verifying that every `rattle/logic/**/antt-project.json` declares at least the union of `native-extensions` of its transitive mounts (preventing regressions like PR `#67`).
- **Verification:**
  - Verify `bazel test //tests/rules:all //tests/config:diagnostics_test //tests/programs/recover:all //tests/programs/assuming/...`, bare-NixOS / `--action_env=PATH` shell-action execution, `--define checked=record`, and full `quest test --tier gate` (`quest-check`, `reference-check`, `rattle-proofs`) on `x86_64-linux` with zero `rattle/build/rattle` rebuild and zero new axioms.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also edits `rattle/bazel/proofs.bzl` and `quest.toml`
- [Eliminate redundant Cargo/AnTT builds in quest.toml and share build/rattle across worktrees](/quest/m1/fast-quest-gates-and-shared-rattle-cache.md) - open PR `#76` also edits `quest.toml`
- [Bound antt-facade verification threads and eliminate write-time RSS doubling](/quest/m1/bound-antt-facade-threads-and-write-rss.md) - open PR `#79` bounds `look_for_damage` scan threads alongside `proofs.bzl` thread scheduling
- [Add --no-cache and native zstd compression for proof interfaces](/quest/m2/compress-proof-interfaces-and-no-cache.md) - Phase-2 follow-up removing PR `#77`'s shell wrapper completely once `rattle --no-cache` lands

## Hosts

- linux
- x86_64 - verifies Bazel rules, bare-NixOS `--action_env=PATH`, `--define checked=record`, hosted AVX-512 verdict test, and `rattle-proofs`
