# [M] Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed

## Goal

Eliminate silent fail-open behaviors across `rattle` and `verified` CLIs: enforce exhaustive per-step option and crate-name validation on all 18 subcommands, forbid partial `.theorem` output without `--trial` and silent 0-byte exit-0 short-circuits, replace blunt `--untracked` with `--no-source-hashes` so sidecar/interface/cfg checks stay active under Bazel, stamp `rattle logic` with compiler hash/axioms/step limits, check `Versions` in `rattle imports`, make non-executable artifact writes atomic, tighten `--axiom` wildcards/unused checks/escaping, and make optimization fallback opt-in (`--allow-fallback`).

Non-goals: altering `--weak-contracts`, `contract-list`, or `--diagnostic-format json` (owned by [`/quest/m2/weak-contract-lints-and-json-cli.md`](/quest/m2/weak-contract-lints-and-json-cli.md)), duplicating PR `#49`'s input-overwrite protection and `FoldHasher` fixes, or modifying `rattle/bazel/rules.bzl` `proves_on_build` / `//:bootstrapped` freshness checks (owned by [`/quest/m2/fail-closed-bazel-and-compiler-stamps.md`](/quest/m2/fail-closed-bazel-and-compiler-stamps.md)).

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ make every `rattle` and `verified` CLI flag, sidecar/logic stamp, `--axiom` selector, and optimization fallback fail closed by default (rejected: keeping silent unused-flag ignoring outside `Step::Build`; keeping `--untracked` disabling sidecar/interface/option checks; leaving `fallback = True` as the default for verdicts and `bootstrap.sh` O3).

- **Exhaustive per-step option & crate-name checks ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L350-L463), [`rattle/compiler/cli/verified/src/options.rt`](/rattle/compiler/cli/verified/src/options.rt#L51-L95)):**
  - Replace the `Step::Build`-only `check_build()` / `check_listed()` validation with an exhaustive per-`Step` option allowlist across all 18 subcommands (and `verified` subcommands), rejecting irrelevant flags (such as `--unproved-module` on `verdict`, or `-O3`/`--stack-size`/`--no-fallback` on `verdict --mir`).
  - Reject duplicate single-valued flags (`--output`, `--crate-name`, `--max-type-depth`, `--processor`, `--profile`, `--max-proof-steps`) and duplicate `--env` keys for the same crate instead of silently last-winning.
  - On all single-crate steps, verify every `--feature`, `--env`, `--edition`, and `--no-debug-assertions` crate prefix matches `--crate-name` so typos fail loudly instead of returning `[]`.
- **Close partial-proof & 0-byte exit-0 shortcuts ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt#L365-L378), [`rattle/compiler/cli/rattle/src/main.rt`](/rattle/compiler/cli/rattle/src/main.rt#L72-L74), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L316-L323)):**
  - Require `--trial` whenever `--only` is passed so `rattle theorem --only` can never emit a partial `.theorem` file that passes `rattle typing`.
  - In `proofs::theorem --tests`, run `start(arguments)` (validating `--logic-hashes` and `--checked-logic`) and verify `ForTests.antt` / specs before short-circuiting on test-free crates rather than exiting 0 with an empty file upfront.
  - Restrict `--if-io-tests` to `theorem` and `verdict` harness steps instead of running before step dispatch on every subcommand in `main.rt:72-74`.
- **Replace blunt `--untracked` with `--no-source-hashes` ([`rattle/compiler/cli/rattle/src/inputs.rt`](/rattle/compiler/cli/rattle/src/inputs.rt#L48-L238), [`rattle/compiler/cli/rattle/src/proofs/beside.rt`](/rattle/compiler/cli/rattle/src/proofs/beside.rt#L21-L48), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L134-L147), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L219)):**
  - Keep sidecar checksums for early-cutoff-safe sidecars (`beside`: `.below` and `.layouts`), `read_interfaces`/`own_interfaces`, and per-crate options (`--feature`, `--env`, `--edition`, `--no-debug-assertions`, `--tests`) ALWAYS recorded and checked, omitting only raw `.rt`/`.antt` source path+content checksums under `--no-source-hashes`.
  - **Preserve Bazel early cutoff (`proofs.rt:140`, `rattle/tests/prover/cutoff.sh`):** Keep `.records` **out** of `.contracts`'s `beside` checksum list (because `.records` changes when a dependency's proofs change and would force every dependent crate to re-prove if hashed into `.contracts`), and verify `.records` integrity independently via its own stamped header/checksum checked only by the crate's own `theorem` step.
  - Never let `Inputs::had_beside` return `true` when `beside` is empty (`inputs.rt:143-146`) for `.below`/`.layouts`; surface non-default per-crate `cfg`/`env`/`edition`/`debug_assertions` in verdict notes ([`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L530-L545)).
  - Update [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L219), [`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl#L25), and the 22 `rattle/tests/prover/**/*.sh` / `variants.sh` scripts from `--untracked` to `--no-source-hashes`, confirming `rattle/tests/prover/cutoff.sh` still passes byte-for-byte.
- **Logic stamps, `imports` version check, atomic artifact writes & strict `--axiom` ([`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L39-L69), [`rattle/compiler/cli/src/steps.rt`](/rattle/compiler/cli/src/steps.rt#L184-L190), [`rattle/compiler/cli/src/disk.rt`](/rattle/compiler/cli/src/disk.rt#L288-L350), [`rattle/compiler/cli/rattle/src/axioms.rt`](/rattle/compiler/cli/rattle/src/axioms.rt#L20-L79), [`rattle/compiler/antt-facade/src/axioms.rs`](/rattle/compiler/antt-facade/src/axioms.rs#L50-L86)):**
  - Stamp `(SOURCE_HASH, logic_axioms, proof_steps)` in `rattle logic`'s `begun`/`libraries` files and verify all three in `start()`.
  - Call `check_versions(&versions)?` in `steps::imports` (matching `steps::link` at `steps.rt:193`).
  - Write all non-executable outputs (`.contracts`, `.theorem`, `.below`, `.layouts`, `.records`, `.axioms`, `.mir`, `.rti`, `.rtc`, `.rto`, `.rtb`) via sibling temporary file + atomic `rename` (matching `write_executable`).
  - Require explicit `crate::*` for crate-wide foreign wildcards (no bare `--axiom foo` authorizing an entire crate), check item kind so `--axiom app::abs::*` never matches imports inside `fn abs`, fail closed on unused `--axiom` selectors, and escape control/newline bytes in `axioms::list_of_logic` / `antt-facade/src/axioms.rs`. Update existing `BUILD.bazel` bare crate `axioms = ["antt"]` to `["antt::*"]`.
- **Fail-closed optimization fallback ([`rattle/compiler/cli/rattle/src/proved.rt`](/rattle/compiler/cli/rattle/src/proved.rt#L159-L179), [`rattle/compiler/cli/rattle/src/config.rt`](/rattle/compiler/cli/rattle/src/config.rt#L71-L84), [`rattle/compiler/cli/verified/src/back.rt`](/rattle/compiler/cli/verified/src/back.rt#L38-L41), [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl#L182-L184), [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L55)):**
  - Replace `--no-fallback` with opt-in `--allow-fallback` (and flip `rattle_binary`'s `fallback` default to `False`, matching `program_test` in [`rattle/tests/defs.bzl`](/rattle/tests/defs.bzl#L130)), so O3 builds, verdicts, `bootstrap.sh` stages 4–5, and `verified compile -O3` fail loudly instead of silently degrading to baseline.
  - Record O3 worker virtual-memory unavailability (`config.leave_library()`) as a fallback error when `--allow-fallback` is unset so `ulimit -v` cannot silently alter dev verdicts; report retries in `verified compile`.
- **Verification & bootstrap:**
  - Add CLI refusal tests for every closed hazard (wrong-step flag, crate typo, duplicate flag, `theorem --only` without `--trial`, stale sidecar under `--no-source-hashes`, stale `logic` axiom/step-limit stamp, mismatched `imports` versions, bare `--axiom` / unused `--axiom` / control chars in logic folder path, and fallback refusal).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - open PR `#49` hardens CLI overwrite protection and `FoldHasher` build IDs
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - open PR `#52` adds new CLI flags/subcommands (`--weak-contracts`, `contract-list`, `--diagnostic-format json`); include them in the per-step option table once merged
- [Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) - sibling Bazel and `SOURCE_HASH` hardening quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
