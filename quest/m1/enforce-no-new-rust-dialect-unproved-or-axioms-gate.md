# [S] Enforce mechanical quest.toml ratchet for no new Rust dialect, unproved modules, or axioms

## Goal

Convert three core [`AGENTS.md`](/AGENTS.md) / [`VISION.md`](/VISION.md) invariants from prose into a sub-second, fail-closed `phase = "fast"` gate (`[tests.repo-invariants]`) in [`quest.toml`](/quest.toml) (zero compiler bootstrap required): mechanically refuse any PR that introduces (1) a new `#![dialect(Rust)]` file or Rattle `.rs` crate source, (2) a new `unproved`, `proved = False`, or `axioms` entry in shipped `rattle/library/**`, `rattle/compiler/**`, or `rattle/logic/**` `BUILD.bazel` files, or (3) broken `.agents/skills` / `.claude/skills` symlinks — allowing those policing rules to be removed from [`AGENTS.md`](/AGENTS.md).

Non-goals: deleting existing legacy `#![dialect(Rust)]` files (owned by [`/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md`](/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md), [`/quest/m2/migrate-tests-off-rust-dialect.md`](/quest/m2/migrate-tests-off-rust-dialect.md), and [`/quest/m4/delete-rust-dialect-and-lang-rust.md`](/quest/m4/delete-rust-dialect-and-lang-rust.md)), proving the 12 existing stdlib `unproved` modules (owned by [`/quest/m4/prove-stdlib-mem-slice-string-unproved.md`](/quest/m4/prove-stdlib-mem-slice-string-unproved.md) and [`/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md`](/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md)), or duplicating [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md)'s AnTT profile assertions and `devloop.sh` expansion.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan`): ✅ convert enforceable `AGENTS.md`/`VISION.md` rules (no new `#![dialect(Rust)]`/`.rs` Rattle code, no new `unproved`/`proved = False`/`axioms` in shipped crates, intact skill symlinks) into a fast mechanical `quest.toml` ratchet gate instead of keeping them as prose in `AGENTS.md` (rejected: relying on prose reminders in `AGENTS.md` and manual PR review; blocking on full deletion of legacy `lang/rust` or existing 12 stdlib `unproved` modules before enforcing non-regression).

- **Add `scripts/check-invariants.sh` (pure Python/POSIX shell, `<1s`, Linux & macOS, fail-closed):**
  - **1. No new `#![dialect(Rust)]` or `.rs` Rattle crate files (diff-based against merge base, plus whole-tree sanity):**
    - Resolve the merge base against `QUEST_BASE` / `QUEST_LAND_BASE` / `origin/main` / `main` (same helper logic as [`scripts/rattle-proofs.sh:27-39`](/scripts/rattle-proofs.sh#L27-L39)).
    - Scan `.rt` and `.rs` files across `rattle/{compiler,library,tools,examples,tests,third_party}`, `rattle/reference/tests`, and `rattle/bazel/harness` (following symlinked Rattle sources in `rattle/third_party/**`; excluding only genuine Rust crates/fixtures: `rattle/compiler/antt-facade/**`, `rattle/bootstrap/**`, `rattle/tests/ffi/**`, `rattle/third_party/*/bootstrap/**`, plus `rattle/tests/dialect/**` so dialect regression tests remain possible until [`/quest/m4/delete-rust-dialect-and-lang-rust.md`](/quest/m4/delete-rust-dialect-and-lang-rust.md) removes the dialect):
      - Use rename detection (`git diff -M`) so moved legacy dialect files compare against their merge-base path instead of flagging false positives.
      - Fail loudly if any `.rt`/`.rs` file adds a crate-level `#![dialect(Rust)]` attribute (matched as an outer attribute line, ignoring Markdown and string literals such as compiler diagnostic messages) where its merge-base version did not have one, or adds a new `.rs` source file inside a Rattle crate (`src/**/*.rs`).
    - When `delete-rust-dialect-and-lang-rust.md` later finishes, tighten the check to a zero-tolerance whole-tree scan (dropping the `rattle/tests/dialect/**` exemption).
  - **2. No new `unproved`, `unproved_tests`, `proved = False`, or `axioms` in shipped `rattle/library/**`, `rattle/compiler/**`, or `rattle/logic/**` `BUILD.bazel` files:**
    - Parse `BUILD.bazel` targets under `rattle/library/`, `rattle/compiler/`, and `rattle/logic/` (excluding `*/tests/**` where negative/unproved test fixtures belong) using Python's AST parser (valid Starlark subset for `BUILD.bazel` keyword args — never fragile regex scraping).
    - Compare every target's `(unproved, unproved_tests, axioms, proved)` tuple against the merge base (or a minimal checked-in baseline if no merge base exists, failing closed on any added module in `unproved` or `unproved_tests`, any added entry in `axioms`, or any new `proved = False` target — while always permitting removals/shrinkage).
    - Print the exact offending `BUILD.bazel` path, target name, and added entry with a clear error message.
  - **3. Skill symlink integrity check:**
    - Check every symlink under `.agents/skills/` and `.claude/skills/` resolves to an existing directory containing a readable `SKILL.md` with valid `name:` and `description:` YAML frontmatter, failing closed on dangling symlinks or missing frontmatter.
- **Wire `[tests.repo-invariants]` into [`quest.toml`](/quest.toml):**
  - Configure `tier = "pr"`, `phase = "fast"`, `nix = false`, `os = ["linux", "macos"]`, `cache = false`, `run = "scripts/check-invariants.sh"` (always fast enough to run alongside `quest-check` with zero `rattle/build/rattle` dependency).
  - Remove any remaining prose policing for `#![dialect(Rust)]`, new `unproved` modules, or new `axioms` from [`AGENTS.md`](/AGENTS.md) once the gate is live.
- **Verification:**
  - Run `scripts/check-invariants.sh` directly on clean HEAD (passes in `<1s` on Linux and macOS).
  - Run negative self-tests (in a temporary branch/worktree or unit-test mode of `scripts/check-invariants.sh`) confirming fail-closed rejection when: (a) a new `.rt` file (including a symlinked source under `rattle/third_party/`, `rattle/reference/tests/`, or `rattle/bazel/harness/`) adds `#![dialect(Rust)]`, (b) a new `.rs` file is added under `rattle/library/core/src/`, (c) a `BUILD.bazel` under `rattle/library/` or `rattle/compiler/` adds an `unproved` module, `unproved_tests` module, `axioms` entry, or `proved = False`, and (d) a dangling skill symlink is present — while confirming that moving an existing legacy dialect file (`git mv`), editing a diagnostic message string mentioning `#![dialect(Rust)]`, removing an `unproved` module or `#![dialect(Rust)]`, adding a test under `rattle/tests/dialect/`, or adding `proved = False` inside `rattle/tests/` passes cleanly.
  - Run `quest check` and `quest test --tier pr`.

## Related

- [Streamline AGENTS.md, VISION.md, skill discovery, and stale quest bootstrap instructions](/quest/m1/streamline-agent-context-skills-and-quests.md) - sibling `m1` quest trimming `AGENTS.md` and adding `.agents/skills` / `.claude/skills` symlinks
- [Auto-select prebuilt antt and active rattle compiler in rattle/user.bazelrc and guard unseeded bootstrap](/quest/m1/auto-select-built-antt-and-rattle-in-bazel.md) - sibling `m1` mechanical guard quest for Bazel flags and unseeded `./bootstrap.sh`
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - mechanizes `overflow-checks`, `antt-appendvec` `debug-assertions`, `devloop.sh --landing`, and seed-migration checks
- [Prove stdlib Any/downcast unproved modules and ban unproved in //library/...](/quest/m4/prove-stdlib-any-downcast-and-ban-unproved.md) - downstream `m4` quest tightening the `library/` `unproved` ratchet to zero
- [Delete #![dialect(Rust)] and lang/rust completely](/quest/m4/delete-rust-dialect-and-lang-rust.md) - downstream `m4` quest deleting `#![dialect(Rust)]` completely
