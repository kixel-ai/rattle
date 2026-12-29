# [S] Unify Miri cache-key hashing across antt/devloop.sh and miri.sh

## Goal

Unify Miri cache-key hashing across [`antt/devloop.sh`](/antt/devloop.sh#L388-L415) and all three `miri.sh` scripts ([`antt/crates/antt-appendvec/miri.sh`](/antt/crates/antt-appendvec/miri.sh), [`antt/kernels/judge/miri.sh`](/antt/kernels/judge/miri.sh), [`antt/kernels/proved/miri.sh`](/antt/kernels/proved/miri.sh)) through a single tracked helper, truthfully regenerate all three `miri-checked` records under Miri, and add deterministic shell self-tests so running any `miri.sh` always produces a key that `devloop.sh` accepts.

Non-goals: weakening or bypassing the Miri tripwire in `devloop.sh`, running Miri inside `quest.toml`'s fast PR gates, or changing unsafe code semantics in `antt-appendvec`, `antt-judge`, or `antt-proved`.

## Plan

Decided 2026-12-28 (triage, `/quest-import`): ✅ unify license-stripped hashing in one tracked helper sourced by all three `miri.sh` scripts, remove `devloop.sh`'s function-export overrides, regenerate all three `miri-checked` records under Miri, and add self-tests (rejected: making `devloop.sh` print the expected key, which leaves `miri.sh` broken and undermines the tripwire; a tiny inline fix without real Miri runs and Bazel proof gates; stopping license-header stripping, which churns `miri-checked` on license edits).

- **Extract shared `below_the_license` helper:**
  - Move `below_the_license` out of [`antt/devloop.sh`](/antt/devloop.sh#L388-L396) into a single canonical helper script (e.g. `antt/tools/miri/below-the-license.sh`) sourced by [`antt/crates/antt-appendvec/miri.sh`](/antt/crates/antt-appendvec/miri.sh), [`antt/kernels/judge/miri.sh`](/antt/kernels/judge/miri.sh), and [`antt/kernels/proved/miri.sh`](/antt/kernels/proved/miri.sh).
  - Preserve license-header stripping for both `#` and `//` headers, `#!` shebangs, and `Modified by (Anthropic|Kixel)` / `See NOTICE` lines (matching commit `d8457425c` / PR `#19`).
- **Delete brittle `export -f` monkey-patching and `xargs` indirection:**
  - In [`antt/crates/antt-appendvec/miri.sh`](/antt/crates/antt-appendvec/miri.sh#L36-L49), replace `| xargs -0 sha256sum` with a direct null-delimited loop (`while IFS= read -r -d '' it; do below_the_license "$it"; done`) so `below_the_license` runs directly with no shell-function export tricks.
  - In [`antt/kernels/judge/miri.sh`](/antt/kernels/judge/miri.sh#L19-L30) and [`antt/kernels/proved/miri.sh`](/antt/kernels/proved/miri.sh#L17-L23), call `below_the_license` directly to hash input files while keeping the outer stream hash on `command sha256sum` (or `below_the_license` with no arguments).
  - Delete `below_the_license` and the `export -f sha256sum xargs below_the_license` overrides from [`antt/devloop.sh`](/antt/devloop.sh#L388-L403) so `devloop.sh` simply calls `bash "$crate/miri.sh" key`.
- **Fail-closed key invalidation:**
  - Include the shared helper file itself (`tools/miri/below-the-license.sh`) in all three `miri.sh` `key()` calculations so edits to the hashing helper invalidate stale `miri-checked` records.
- **Deterministic shell self-tests:**
  - Add shell self-tests (e.g. under `antt/tools/miri/`) covering files with and without license headers, `#!` shebangs, `Modified by Anthropic` and `Modified by Kixel` notices, filenames containing spaces or special characters, `miri.sh key` == `devloop.sh` parity, and invalidation when the helper changes. Wire the self-test into `antt/devloop.sh`.
- **Regenerate records & verify:**
  - Run all three `miri.sh` scripts on an `x86_64-linux` host with `miri` + `rust-src` installed under an isolated `RUSTUP_HOME` (keeping timed toolchains clean) to truthfully regenerate `antt/crates/antt-appendvec/miri-checked`, `antt/kernels/judge/miri-checked`, and `antt/kernels/proved/miri-checked`, and verify `antt/devloop.sh`'s Miri gate passes.
  - Note: `ANTT_SOURCE_STAMP` in [`antt/crates/antt-elab/build.rs`](/antt/crates/antt-elab/build.rs#L124-L154) does not hash `miri.sh` or `miri-checked`, so no `./bootstrap.sh build/rattle` rebuild is needed; however [`quest.toml`](/quest.toml) path globs match `antt/crates/**` and `antt/kernels/**`, so verify `antt-tests`, `bootstrap-static`, `rattle-library-proofs`, and `rattle-compiler-proofs` pass on `x86_64-linux`.
  - Coordinate with open PR `#29` ([`/quest/m1/community-antt-speedups.md`](/quest/m1/community-antt-speedups.md)), which also modifies `antt-appendvec` and `kernels/judge`.

## Closes

- [#44](https://github.com/kixel-ai/rattle/issues/44)

## Related

- [Port verified community AnTT speedups (judge leaf-set, appendvec tiers, SCC mutual blocks)](/quest/m1/community-antt-speedups.md) - open PR `#29` edits `antt/crates/antt-appendvec` and `antt/kernels/judge`, overlapping their `miri-checked` records

## Hosts

- linux
- x86_64 - runs all three `miri.sh` scripts (in an isolated `RUSTUP_HOME` with `miri` + `rust-src`), `antt/devloop.sh`, and `quest.toml` proof gates
