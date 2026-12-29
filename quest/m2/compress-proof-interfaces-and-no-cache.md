# [M] Add --no-cache and native zstd compression for proof interfaces

## Goal

Capture the Phase-2 disk and write-I/O wins unlocked by PR `#77` and PR `#80` ([`rattle/docs/cas-manifest-spike.md`](/rattle/docs/cas-manifest-spike.md)) without introducing a third CAS storage layer or weakening AnTT cache/interface soundness: (1) add `rattle --no-cache` backed by an explicit `antt-elab` write-suppression mode (keeping read-only `cache_below` for `checked_logic` and dependency interfaces plus in-memory `Own::hands_back` interface emission, while suppressing ~35 GiB/build of dead `.oantt` file writes and removing PR `#77`'s `run_shell` wrapper), (2) measure and eliminate redundant uncompressed `Interface` duplication in unsliced `.typing` outputs (~42 GiB compiler graph), and (3) add native per-block/per-part zstd compression directly inside [`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs) preserving `ByNeed` random access and `Head::hash`/checksum verification, bringing the cold Bazel output base from ~44.8 GiB toward <8 GiB.

Non-goals: building a standalone content-addressed store (CAS) or external manifest layer (rejected by PR `#80` after +6.2s warm reconstruction overhead), changing AnTT's kernel or weakening cache/interface validation (coordinate cleanly with open PRs `#45` and `#49`), or building a resident multi-crate proving server (rejected by PR `#84`).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ turn PR `#77` and PR `#80`'s measured 8.1x zstd ratio (`2,708 MiB -> 334 MiB` on stdlib) into a scoped `m2` quest for `rattle --no-cache`, unsliced `.typing` dedup, and native in-process zstd `Interface` framing (sequenced alongside PRs `#45`/`#49` on `interface.rs`), while skipping offline CAS and resident prover daemons (rejected: building an offline CAS manifest layer; keeping 35 GiB/build write-then-delete `.oantt` churn and 44.8 GiB uncompressed Bazel output bases).

- **Add `rattle --no-cache` via explicit `antt-elab` `.oantt` write suppression and remove PR `#77`'s Bazel shell wrapper ([`antt/crates/antt-elab/src/session/options.rs`](/antt/crates/antt-elab/src/session/options.rs#L127-L170), [`prelude.rs`](/antt/crates/antt-elab/src/session/prelude.rs#L85-L98), [`checks.rs`](/antt/crates/antt-elab/src/session/checks.rs#L1130-L1165), [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L439), [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L180-L195)):**
  - Today PR `#77` still writes ~35 GiB of `.oantt` scratch caches to disk on every cold proof build only for `proofs.bzl`'s `run_shell` `EXIT` trap to `rm -rf` them seconds later. Note that simply setting `CheckOptions.cache = None` does **not** work: `prelude.rs:92` rejects reading interfaces when `cache` is `None`, `options.rs:148` ignores `cache_below` (`checked_logic` and dependency interfaces) without `cache`, and `checks.rs:1143-1160` (`write_parts`) requires a cache directory and cached/encoded module provenance to emit `Leaves::Interface` parts.
  - Extend `antt-elab` (`CheckOptions` / `Cache` in `options.rs`, `prelude.rs`, and `checks.rs`) with an explicit no-disk-write / in-memory-part mode (e.g., separating read-only `cache_below` + `Own::hands_back` interface emission from writing `.oantt` scratch files to a cache directory, with zero `.cache` directory required when `Own::hands_back` or `Leaves::Nothing` is used). Audit the soundness boundary carefully: preserve identical module hashing, `rests_on` / axiom / hole / refusal accounting, and `by_need` / `has_a_file` checks, and add `antt-elab` unit tests asserting byte-identical `handed_back` parts, verdicts, and axiom sets with disk `.oantt` writes enabled vs suppressed.
  - Wire `--no-cache` on `contracts`, `theorem`, `typing`, and `verdict` steps in `rattle` (`arguments.rt`, `proofs.rt`, `antt-facade/src/check.rs`) while preserving default cache writing for `logic`, `.dev` trials, and `--//bazel:keep_proof_caches=true` / `bootstrap/recheck`.
  - When `keep_proof_caches = False`, pass `--no-cache` and switch `_run_step` in `rattle/bazel/proofs.bzl` back to direct `actions_for(ctx).run(executable = compiler, ...)` (zero shell wrapper, zero temp `.cache` directory creation/deletion).
- **Measure and cut unsliced `.typing` `Interface` duplication ([`rattle/compiler/cli/rattle/src/proofs.rt:498-509`](/rattle/compiler/cli/rattle/src/proofs.rt#L498-L509)):**
  - PR `#80` only measured the 7 `sliced = True` stdlib crates (2.7 GiB total, where `.typing` is a 7-byte `passed\n` marker) and missed the ~42 GiB unsliced `compiler/` graph where `typing()` calls `write_theorem(...)` writing another full uncompressed `Interface` alongside `.theorem`.
  - Profile `.contracts` vs `.theorem` vs `.typing` disk totals across `//compiler:proved //compiler:verdicts`, and either avoid duplicating already-written `.theorem` bytes when `.typing` can reference/compact them (while preserving Bazel action inputs and `--define checked=record|take`) or shrink both via native zstd below.
- **Native block/part zstd compression in [`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs):**
  - Coordinate with open PR `#45` (`antt-cache-soundness`) and PR `#49` (`antt-deserialization-and-security-hardening`) on `interface.rs` framing/bounds checks before editing.
  - Compress each `SHARE` chunk or per-module part with zstd (level 1–3, benchmarked for wall-time vs size) inside `encode_interface` / `Interface::reader` while preserving:
    - Random-access `ByNeed` module reads (no full-file decompression on warm typing/verdict),
    - `Head::hash` SHA-256 identity and per-block integrity verification,
    - Strict bounded decompression lengths (failing closed on corrupted/bomb frames per PR `#49`),
    - Zero-copy or streaming writes avoiding RSS doubling (compatible with PR `#79`'s `bound-antt-facade-threads-and-write-rss`).
  - Also fix the broken `pull/60` link (`issues/60`) in [`rattle/docs/cas-manifest-spike.md:140`](/rattle/docs/cas-manifest-spike.md#L140).
- **Check intra-crate per-function arena eviction (note from PR `#84`):**
  - PR `#84` never tested per-function elaborator/proof-term eviction; if open PR `#55` (`prover-memory-scaling-and-gat-proofs`) has not already bounded intra-crate `theorem` peak RSS, file a focused non-daemon issue with measured `//compiler/cli/rattle` RSS data rather than bundling it here.
- **Benchmark, bootstrap, & verify:**
  - Run paired before/after measurements on both `library/core..std` and full `//compiler:proved //compiler:verdicts` recording: total Bazel output-base disk footprint (target `<8–10 GiB`, down from `44.8 GiB`), cold and warm wall time (must not regress warm typing latency!), total disk bytes written, and peak cgroup RSS.
  - Verify `--//bazel:keep_proof_caches=true` + `bootstrap/recheck`, `--define checked=record|take`, and `.dev` trials continue working identically.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`, `rattle-proofs`) with zero new axioms.

## Required

- [Close AnTT cache soundness bugs (atomic writes, input verification, transitive axiom reporting)](/quest/m2/antt-cache-soundness.md) - open PR `#45` hardens `interface.rs` and cache checks; land before adding native zstd framing
- [Fix AnTT deserialization, security, symlink, and x86-run hardening bugs](/quest/m2/antt-deserialization-and-security-hardening.md) - open PR `#49` hardens interface deserialization bounds; land before adding bounded zstd decompression

## Related

- [Bound antt-facade verification threads and eliminate write-time RSS doubling](/quest/m1/bound-antt-facade-threads-and-write-rss.md) - open PR `#79` modifies `interface.rs` write memory
- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - fixes PR `#77`'s shell wrapper in `m1` before `--no-cache` removes it here
- [Immutable proof cache spike](/rattle/docs/cas-manifest-spike.md) - PR `#80` measurements motivating native zstd over offline CAS

## Hosts

- linux
- x86_64 - benchmarks stdlib + compiler output-base footprint, rebuilds `rattle/build/rattle` (stages 4 == 5), and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
- macos - verifies `bootstrap-static` (`check-static.sh`) builds with zstd in `antt-facade`
