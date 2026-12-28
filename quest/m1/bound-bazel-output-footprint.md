# [M] Bound Bazel output base footprint and avoid custom /tmp output roots

## Goal

Cut per-checkout `rattle` Bazel output bases from ~80–87 GiB by making unused per-step `*.cache/*.oantt` retention opt-in for `bootstrap/recheck`, evaluating and bounding shared Bazel caches without adding noncanonical `/tmp` output roots, and verifying cold/warm-resume disk high-water across concurrent worktrees.

Non-goals: host-level pressure eviction and `/cache` cleanup (tracked in [`kixel-ai/dotfiles#1926`](https://github.com/kixel-ai/dotfiles/issues/1926)), editing `AGENTS.md` agent rules, or modifying compiler/AnTT artifact formats (`--no-cache`, `.typing` deduplication, compressed `Interface`) in Phase 1 before measuring whether post-elision steady-state size still crowds `/cache`.

## Plan

Decided 2026-12-28 (triage, `/quest-import`): ✅ scope this `[M]` `m1` quest to Phase 1 (pure-Bazel dead-`*.cache` elision with an opt-in flag for `bootstrap/recheck`, empirical disk/cache measurement across concurrent worktrees, and docs against custom `/tmp` output roots), gating any Phase 2 compiler-side artifact format quest on measured post-Phase-1 disk pressure (rejected: blindly enabling `--disk_cache`/`--repository_cache` first, which duplicates ~38 GiB of dead `.cache` files while `external/` is only ~21 MiB; folding into [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md), which delays the urgent OOM fix and bloats scope; closing and relying solely on [`kixel-ai/dotfiles#1926`](https://github.com/kixel-ai/dotfiles/issues/1926) eviction, which triggers multi-hour cold rebuilds while leaving 38 GiB/checkout of dead files; jumping straight to compiler-side compression/`Interface` rewrites before capturing the free ~44% Bazel-only win).

- **Elide ~38 GiB (~44%) of dead per-step `*.cache/*.oantt` outputs by default in [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl):**
  - Declare a public boolean Bazel build setting `//bazel:keep_proof_caches` (default `False`) in [`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel) (using a Starlark `config.bool(flag = True)` rule matching [`rattle/bazel/limits.bzl`](/rattle/bazel/limits.bzl), or `@bazel_skylib//rules:common_settings.bzl`'s `bool_flag`) and wire it into `PROOF_ATTRIBUTES` in [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl).
  - When `keep_proof_caches` is `False` (default): in `_run_step` ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl)), do not declare `<output>.cache` as a kept Bazel output directory. Instead, invoke `rattle` via `actions_for(ctx).run_shell(...)` with a wrapper that removes any pre-existing `<output>.cache` before invoking `rattle` and cleans it up on exit (`trap 'rm -rf "$cache"' EXIT` — do not `exec` `rattle`, so the `EXIT` trap runs on both success and failure). This preserves AnTT's soundness invariant that `<output>.cache` starts empty ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl)) and leaves zero stale `*.cache` directories under both sandboxed and `--spawn_strategy=local` runs. Keep `arguments` unchanged so [`rattle/bazel/checked.bzl`](/rattle/bazel/checked.bzl) and [`rattle/bazel/checked.sh`](/rattle/bazel/checked.sh) (`--define checked=record|take`, which already filter out `.cache` from archived `results` and hash `compiler` + `arguments` + `inputs`) stay compatible.
  - When `keep_proof_caches` is `True` (`--//bazel:keep_proof_caches=true`): preserve exact current behavior (declaring `<output>.cache` as a directory output and running via `actions_for(ctx).run(...)`) so [`rattle/bootstrap/recheck/caches.sh`](/rattle/bootstrap/recheck/caches.sh) continues to locate every `bazel-bin/.../*.$step.cache` directory. Document `--//bazel:keep_proof_caches=true` on the `bazel build --define checked=off //compiler/cli/verified` command in [`rattle/bootstrap/recheck/README.md`](/rattle/bootstrap/recheck/README.md).
  - Leave `checked_logic` outputs (`bazel/checked_logic`, `bazel/checked_linux_logic`, `compiler/*logic`), `.dev` trials ([`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl), [`rattle/tests/prover/dev/check.sh`](/rattle/tests/prover/dev/check.sh)), and direct CLI cache tests ([`rattle/tests/prover/hypotheses.sh`](/rattle/tests/prover/hypotheses.sh)) unchanged, since they actively read their own cache directories.
- **Measure before committing to shared `--disk_cache` or Phase 2 compiler changes:**
  - Measure cold full-gate peak disk, steady-state output-base size (~49 GiB expected after step 1, down from ~80–87 GiB), and warm-resume time across two concurrent worktrees on `x86_64-linux`.
  - Only enable or recommend `--disk_cache` + `--experimental_disk_cache_gc_max_size` (e.g. in [`rattle/.bazelrc`](/rattle/.bazelrc) or docs) if total disk high-water (shared disk cache + live output bases) actually improves, since `--disk_cache` retains a second copy of materialized outputs and `external/` is only ~21 MiB.
  - If post-Phase-1 steady-state size (~49 GiB/checkout, dominated by ~41.6 GiB of `.theorem`/`.typing`/`.contracts` `Interface` files) still crowds `/cache` across concurrent worktrees, file a follow-up `m2` compiler quest (subject to `AGENTS.md` `rattle/build/rattle` bootstrap + full compiler/stdlib re-proving gates) covering: `rattle --no-cache` (`CheckOptions.cache = None` in [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs) wired from [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt)), deduplicating `.typing`'s full `Interface` copy for unsliced crates, and compressed `Interface` encoding in [`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs) (coordinating with [`kixel-ai/rattle#45`](https://github.com/kixel-ai/rattle/pull/45)).
- **Avoid `/tmp/rattle-bazel-*` custom `--output_user_root` sprawl:**
  - Keep zero references to custom `--output_user_root` or `/tmp/rattle-bazel-*` in `kixel-ai/rattle` (those were ad-hoc agent workarounds for [`kixel-ai/rattle#58`](https://github.com/kixel-ai/rattle/issues/58) and [`kixel-ai/rattle#61`](https://github.com/kixel-ai/rattle/issues/61) that bypassed `~/.cache/bazel` and host GC).
  - Rely on [`kixel-ai/rattle#58`](https://github.com/kixel-ai/rattle/issues/58) and [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md) (`#61`) to eliminate Bazel server contention and cgroup traps, and document in [`rattle/README.md`](/rattle/README.md) (not `AGENTS.md`) not to pass custom `/tmp` `--output_user_root` flags so host cleanup ([`kixel-ai/dotfiles#1926`](https://github.com/kixel-ai/dotfiles/issues/1926)) can manage canonical output roots.
- **Verification:**
  - Confirm `//library/core`, `//library/os`, `//library/access`, `//library/heap`, `//library/global`, `//library/alloc`, `//library/std`, `//compiler:proved`, and `//compiler:verdicts` pass with default `keep_proof_caches=False` (and verify `--spawn_strategy=local` on a targeted crate) leaving zero `*.cache` directories (and zero `*.cache/*.oantt` files) under `bazel-bin`.
  - Confirm `--//bazel:keep_proof_caches=true` still produces the `bazel-bin/.../*.$step.cache` directories expected by [`rattle/bootstrap/recheck/caches.sh`](/rattle/bootstrap/recheck/caches.sh).
  - Confirm `.dev` trials (`bazel test //tests/prover/dev:dev_test`, exercising [`rattle/tests/prover/dev/check.sh`](/rattle/tests/prover/dev/check.sh)) and direct CLI cache tests (`bazel test //tests/prover:hypotheses_test`, exercising [`rattle/tests/prover/hypotheses.sh`](/rattle/tests/prover/hypotheses.sh)) still pass.
  - Report before/after cold peak disk, steady-state output-base size, and warm-resume time across two concurrent worktrees.

## Closes

- https://github.com/kixel-ai/rattle/issues/60

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - eliminates Bazel server cgroup traps (`#61`) and coordinates with `#58` so custom `/tmp` output roots are unnecessary
- [`kixel-ai/dotfiles#1926`](https://github.com/kixel-ai/dotfiles/issues/1926) - host-side Bazel cache and `/tmp` cleanup
- [`kixel-ai/rattle#45`](https://github.com/kixel-ai/rattle/pull/45) - AnTT cache and interface soundness (coordinate if a Phase 2 compiler-side `Interface` compression quest is filed)

## Hosts

- linux
- x86_64 - runs full library/compiler Bazel proofs and multi-worktree disk measurements
