# [M] Make AnTT CLI, antt-project.json, and antt-core independent rechecker fail closed

## Goal

Eliminate fail-open defaults and silent false-assurance behaviors in `antt`, `antt-core`, and `antt-project.json`: bind `antt-core` cache verification to `.antt` sources and cross-module hashes while enabling `census()` on `--kernel new` (macOS/non-Linux), reject invalid `ANTT_CACHE_DIR` / `--recheck-links` / `antt interface` invocations, return non-zero exit codes for `--allow-holes` / skipped child modules / unaccepted-axiom queries, enforce strict `antt-project.json` schema and axiom allowlist hygiene (`C126`), and refuse symlinks in `antt fmt` (`E296`).

Non-goals: replacing `.oantt` with a CAS store (spiked in [`/quest/m2/spike-cas-manifest-cache.md`](/quest/m2/spike-cas-manifest-cache.md)), or duplicating PR `#45` (`C93`/`C104`/`C117`/`C125`), PR `#49` (wire deserialization, symlink parse redaction, `antt interface` overwrite protection), or PR `#52` (`antt report --goals`).

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ make `antt-core`, `antt` CLI cache/exit codes, `antt-project.json`, and `antt fmt` fail closed with explicit opt-ins for partial/uncached/unlinked modes (rejected: keeping stderr `note:` warnings with exit 0 on `ANTT_CACHE_DIR=""`, `--allow-holes`, unknown `antt-project.json` keys, and skipped `mod` children; leaving `antt-core --kernel new` without `census()` on macOS).

- **Harden `antt-core` independent kernel rechecker ([`antt/crates/antt-core/src/files.rs`](/antt/crates/antt-core/src/files.rs#L36-L78), [`files.rs`](/antt/crates/antt-core/src/files.rs#L186-L210), [`antt/crates/antt-core/src/lib.rs`](/antt/crates/antt-core/src/lib.rs#L215-L254), [`lib.rs`](/antt/crates/antt-core/src/lib.rs#L470-L496)):**
  - Today `antt-core` ignores `.oantt` `source`/`seal`/`content`/`import`/`saw` hashes (passing stale or mixed-commit caches with exit 0), silently skips `without-holes/`, `carried/`, and `.iantt` files, disables `census()` whenever `--kernel new` is used (which is mandatory on macOS!), and comma-splits `--allow-axioms` without checking unused/misspelled names.
  - Require `--project DIR` (or explicit `--unchecked-cache-only`) so `antt-core` hashes `.antt` sources and verifies `source`, `seal`, and cross-module `import`/`saw` hashes by default.
  - Refuse (exit 2) when uninspected `.oantt`/`.iantt` files or subdirectories (`without-holes/`, `carried/`) exist in an input directory unless explicitly selected/excluded.
  - Implement `census()` on `antt_judge::Kernel` so `--kernel new` performs the exact same kernel-side `on_trust`/`absent`/bodyless audit as `Proved` on both Linux and macOS.
  - Support repeated `--allow-axiom NAME` (in addition to validated `--allow-axioms`), fail on malformed or duplicate names by default, and make unused-allowlist refusal in `antt-core` opt-in via `--strict-axioms` (preserving [`rattle/bootstrap/recheck/recheck.sh:39`](/rattle/bootstrap/recheck/recheck.sh#L39), which intentionally passes `--allow-axioms Prim.Axiom.lem,Prim.Axiom.ac` and then asserts `axioms: none`).
  - Update [`rattle/bootstrap/recheck/recheck.sh`](/rattle/bootstrap/recheck/recheck.sh) and [`rattle/bootstrap/recheck/claim.sh`](/rattle/bootstrap/recheck/claim.sh) to pass `--unchecked-cache-only` where `recheck.sh` compares cache outputs against freshly checked source listings, and to emit relative `mounts` paths (via `realpath --relative-to`, keeping absolute paths refused in `antt-project.json` by default).
- **Fix fail-open CLI cache & interface flags ([`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L5485-L5525), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L5815-L5826), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L6148)):**
  - Stop `cache_dir` (`lib.rs:5485-5525`) from falling back to `$XDG_CACHE_HOME/antt` / `$HOME/.cache/antt` when `ANTT_CACHE_DIR` is empty or relative: treat empty `ANTT_CACHE_DIR=""` as explicitly disabling the cache (or fail with exit 2) and reject relative paths with exit 2 so isolated CI/agent runs can never silently trust/pollute `~/.cache/antt`.
  - Fix `--recheck-links` parsing (`lib.rs:5817-5824`) to reject missing or `-`-prefixed values (fixing `--recheck-links --no-cache` silently eating `--no-cache` as a folder path!) and reject simultaneous `--interfaces` + `--recheck-links`.
  - Allow `--no-cache` and `--recheck-links DIR` on `antt interface`, and require an explicit `--trust-unlinked-interfaces` flag instead of hardcoding `Taken::Unlinked` (`lib.rs:6148`).
- **Fail-closed exit codes & query commands ([`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L749-L795), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L1106-L1113), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L1170-L1182), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L4820-L4899), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L6346-L6458)):**
  - Return a distinct non-zero exit status (e.g., exit `4`) for `Verdict::AcceptedWithHoles` (adding an explicit `--exit-zero-with-holes` only if editor integrations require it) so CI gates never pass with open holes.
  - Always refuse `antt check FILE` (unless `--single-file` is passed) whenever `FILE` declares `mod` children that would go unchecked, even when `FILE` contains declarations (removing the `checked.decls.is_empty()` blind spot at `lib.rs:1106-1113`).
  - Make `antt print FILE NAME`, `antt type`, and `antt nf` exit non-zero if `NAME` rests on unaccepted axioms or if `FILE` has rejections (unless `--partial` / `--allow-axioms` is explicitly passed), instead of calling `verdict_were_its_axioms_accepted()` and exiting 0.
- **Strict `antt-project.json` schema, axiom hygiene, TOCTOU (`C126`), and `antt fmt` symlink refusal (`E296`) ([`antt/crates/antt-elab/src/project/file.rs`](/antt/crates/antt-elab/src/project/file.rs#L112-L156), [`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L615-L630), [`lib.rs`](/antt/crates/antt-cli/src/lib.rs#L5606-L5616)):**
  - Reject unknown top-level keys in `antt-project.json` with exit 2 instead of silently stashing them in `Project::unread`.
  - Validate `"axioms"` entries (well-formed `library.Module.item`, duplicate-free) and fail full project checks when stale/unused allowlist entries remain so deleted axioms cannot be silently re-introduced.
  - Reject absolute paths in `"src"` and `"mounts"` (updating `recheck.sh` and `claim.sh` to write relative mount paths; fail on `PermissionDenied` in `has_a_real_path`), and read `antt-project.json` once per CLI invocation (`C126`).
  - Refuse symlinks in `antt fmt` (`symlink_metadata().is_symlink()`, exit 2 unless `--follow-symlinks`) so formatting never overwrites targets outside the repository (`E296`).
- **Verification:**
  - Add CLI and `antt-core` integration tests for every closed hazard (stale source hash in `antt-core`, `without-holes/` refusal, `--kernel new` `census()`, `ANTT_CACHE_DIR=.cache` refusal, `--recheck-links --no-cache` refusal, `--allow-holes` exit 4, `antt check src/Lib.antt` with unchecked `mod` child, unknown `antt-project.json` key, unused `"axioms"` entry in `antt check DIR` and `antt-core --strict-axioms`, `antt fmt` symlink refusal, and an end-to-end check of `recheck/claim.sh` + `recheck/recheck.sh`).
  - Update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md), [`antt/docs/tooling.md`](/antt/docs/tooling.md), and [`antt/docs/what-accepted-says.md`](/antt/docs/what-accepted-says.md).
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`) on Linux and macOS (`aarch64-darwin` verifying `antt-core --kernel new` `census()`).

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - open PR `#45` hardens cache locking and link records
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - open PR `#49` hardens wire readers and symlink parse redaction
- [Spike immutable CAS and manifest store for AnTT cache and Rattle interfaces](/quest/m2/spike-cas-manifest-cache.md) - open PR `#80` explores CAS persistence

## Hosts

- linux
- x86_64 - runs full `antt-tests`, `reference-check`, and `antt-core` proved-kernel tests
- macos - verifies `antt-core --kernel new` `census()` and `bootstrap-static` portability
