# [S] Gate //tests/errors and //tests/ffi/images in merge-queue and PR tiers

## Goal

Close the test-selection blind spots exposed by [PR `#226`](https://github.com/kixel-ai/rattle/pull/226) and [PR `#259`](https://github.com/kixel-ai/rattle/pull/259) (zero compiler, logic, or bootstrap changes): wire `flake.nix` and `flake.lock` into `[tests.rattle-proofs].paths` (selecting `//tests/ffi/images/...` in PR tier), run `//tests/errors/...` and `//tests/ffi/images/...` unconditionally in the full `nightly` / `release-gate` suite of [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh#L534-L539), and select `//tests/errors/...` in the affected-only `pr` and `gate` tiers whenever `rattle/library/{core,std}` or compiler packages change.

Non-goals: duplicating [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) (`//compiler:runs`, `//tests/{prover,unproved,rules,config}/...`, and `antt/devloop.sh --landing`), modifying `rattle/bootstrap*.sh` or compiler freshness stamps (owned by [`/quest/m1/harden-dev-and-library-only-compiler-stamps.md`](/quest/m1/harden-dev-and-library-only-compiler-stamps.md)), or changing `rattle/bazel/` rules.

## Plan

Decided 2027-01-02 (orchestrator, `/quest-plan` 2027-01-02 audit): ✅ plan a standalone zero-bootstrap `[S]` `m1` quest for `//tests/errors/...`, `//tests/ffi/images/...`, and `flake.nix` gate selection rather than bundling it with bootstrap/stamp edits or waiting for `[M]` `close-quest-toml-gates-and-kernel-assertions.md` (rejected: combining with `harden-dev-and-library-only-compiler-stamps.md`, which would block this zero-bootstrap gate fix behind a 5-stage bootstrap and PR `#201`; leaving `//tests/errors/...` and `//tests/ffi/images/...` unexecuted until a random batch touches them).

- **Root cause (`#226` & `#259`):**
  - PR `#33` moved `out_of_bounds` into `core::panicking` and broke `//tests/errors:thread_locals/failing_test` on `main` without failing PR or merge-queue gates because `full_gate_targets` omits `//tests/errors/...`, forcing five subsequent PRs (`#46`, `#106`, `#135`, `#139`, `#110`) to carry duplicate 1-line fixes until PR `#259`.
  - `flake.nix` lacked `glibc.static` in its gcc wrapper, breaking `//tests/ffi/images:{static_test,static_movable_test}` across `#131`, `#129`, `#30`, `#56`, and a 90-minute merge-queue batch (`run 53097421056`) because `quest.toml` omits `flake.nix`/`flake.lock` from `[tests.rattle-proofs].paths` and `full_gate_targets` omits `//tests/ffi/images/...`.
- **Update [`quest.toml`](/quest.toml#L173-L214) and [`scripts/with-fhs`](/scripts/with-fhs):**
  - Add `"flake.nix"` and `"flake.lock"` to `[tests.rattle-proofs].paths`.
  - On NixOS, when `flake.nix` or `flake.lock` is in the candidate diff, enter the **checkout's own** `nix run .#fhs -- ...` (bypassing any ambient `rattle-fhs` on `PATH` and ignoring inherited `RATTLE_IN_FHS=1` via an explicit opt-in like `RATTLE_FORCE_CHECKOUT_FHS=1` in [`scripts/with-fhs`](/scripts/with-fhs) or a dedicated PR-tier check) so `flake.nix` edits always execute against the edited FHS shell rather than the host's stale shell.
- **Update [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh#L60-L165) & [`scripts/rattle-proofs.sh:534-620`](/scripts/rattle-proofs.sh#L534-L620):**
  - Add a dedicated classifier arm for `flake.nix|flake.lock` that records `//tests/ffi/images` in `touched_tests` (without setting `touched_compiler_or_logic` or `touched_bootstrap`), so a `flake.nix`-only diff runs `//tests/ffi/images/...` in PR tier instead of falling through to the safety net (`//library/core` and `//tools/format/cli:cli_test`).
  - Force Bazel to relink and re-run `//tests/ffi/images/...` whenever the host gcc wrapper changes: compute a digest of the resolved gcc wrapper store path and its `nix-support/cc-ldflags` (and `nix-support/build-id.specs` / `cc-wrapper-hook` when present) and pass it via `--action_env=RATTLE_CC_WRAPPER_STAMP=<sha256>` (plus `--nocache_test_results` on `flake.nix`/`flake.lock` diffs) so warm local output bases and remote caches cannot serve stale link results from an earlier FHS shell.
  - Add `//tests/errors/...` and `//tests/ffi/images/...` to the full async suite (`full_nightly_targets`, or `full_gate_targets` if landing ahead of [`/quest/m1/ten-minute-main-merge-gate.md`](/quest/m1/ten-minute-main-merge-gate.md)) so every nightly / `release-gate` run verifies both suites unconditionally.
  - In affected-only target selection (`tier = pr` and affected-only `tier = gate`), add `//tests/errors/...` whenever `touched_library` includes `core` or `std` or when `touched_compiler_pkgs` is non-empty (since `//tests/errors` expected diagnostics depend on both stdlib panic frames and compiler diagnostics), and add `//tests/ffi/images/...` whenever `flake.nix`, `flake.lock`, or `rattle/tests/ffi/**` changes — avoiding running unrelated suites on unaffected `main` merges.
- **Verification:**
  - Verify `quest test --tier pr` runs cleanly with zero compiler rebuild on this branch, and verify target-selection cases for diffs touching `flake.nix`, `rattle/library/core/...`, `rattle/library/std/...`, and `rattle/compiler/...`.
  - **Negative check:** temporarily remove `-L${p.glibc.static}/lib` from [`flake.nix`](/flake.nix#L89-L91) inside an existing NixOS FHS shell (`RATTLE_IN_FHS=1` with a warm Bazel cache) and confirm `quest test --tier pr` enters the checkout's `.#fhs`, relinks, and **fails** on `//tests/ffi/images:static_test` and `static_movable_test`; then restore `flake.nix` and confirm it passes.
  - Run `bazel test //tests/errors/... //tests/ffi/images/...` against the active compiler and run `quest test --tier gate`.

## Related

- [Switch tier = gate to affected-only proofs, dual compiler checks, and fail-fast --nokeep_going](/quest/m1/ten-minute-main-merge-gate.md) - switches `tier = gate` to affected-only selection (keeping full sweeps in `nightly` / `release-gate`)
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - sibling `m1` gate quest covering `//compiler:runs` and `//tests/{prover,unproved,rules,config}/...`
- [Harden //:development and library-only compiler stamp freshness checks](/quest/m1/harden-dev-and-library-only-compiler-stamps.md) - companion `m1` quest from the 2027-01-02 PR audit

## Hosts

- linux
- x86_64 - runs `scripts/rattle-proofs.sh`, `//tests/errors/...`, and `//tests/ffi/images/...`
