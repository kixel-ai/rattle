# [M] Spike immutable CAS and manifest store for AnTT cache and Rattle interfaces

## Goal

Prototype and benchmark an opt-in immutable, zstd-compressed content-addressed blob store (CAS) plus canonical DAG manifest shared by `antt-elab` and `rattle/compiler/antt-facade`—decoupling semantic kernel-checked caching from pretty-print/report formatting—to prove whether replacing the mutable `.oantt` directory cache and bespoke uncompressed `Interface` wrapper eliminates `C93`/`C104`/`C125`-class soundness hazards by construction and cuts per-checkout proof disk usage from ~80–87 GiB toward <10 GiB.

Non-goals: delaying or superseding open soundness PRs `#45` (`antt-cache-soundness.md`) and `#49` (`antt-deserialization-and-security-hardening.md`), changing AnTT's kernel typing rules, or silently weakening cache soundness.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ run a time-boxed spike for a unified immutable CAS + manifest architecture after near-ready `m1`/`m2` cache/soundness PRs (`#45`, `#49`, `#60`) rather than piling a third cache layer on top of mutable `.oantt` folders and uncompressed `Interface` files (rejected: replacing `#45`/`#60` mid-flight; skipping cache architecture redesign).

- **Architecture under test ([`/antt/crates/antt-elab/src/incr/mod.rs`](/antt/crates/antt-elab/src/incr/mod.rs), [`/antt/crates/antt-elab/src/artifact.rs`](/antt/crates/antt-elab/src/artifact.rs), [`/rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs), [`/rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt)):**
  - Today `incr/` tracks 9 read channels including display-only questions (`ConShared`, `NameTaken`, `HeaderBrings`, `BeginsAPath`, `Standing`), while `antt-facade/src/interface.rs` bolts on a second custom container format (4 KiB xxHash64 blocks + SHA-256 tail + split `.records`), and `proofs.rt` re-writes full uncompressed `Interface` payloads from `.theorem` into `.typing` (~41.6 GiB of `.theorem`/`.typing`/`.contracts` plus ~38 GiB of dead `.cache/*.oantt` per checkout).
  - Prototype an opt-in CAS + manifest backend:
    1. Write every immutable module/item core payload once under `<full-sha256>` (write-to-temp + atomic rename, zstd-compressed, never mutated in place).
    2. Cache *kernel-checked semantic core items + transitive dependency/axiom digests* by canonical SHA-256 key, rendering human-readable reports lazily only on refusal or explicit query (avoiding display-coupling read channels).
    3. Emit a compact canonical manifest for `contracts`, `theorem`, and `typing` referencing CAS blob hashes (eliminating duplicate `.theorem` -> `.typing` interface copies and dead `.cache` directories) with transitive axiom sets computed as a pure monotonic DAG union over referenced manifests.
- **Measurement & soundness proof points:**
  - Run the prototype on `library/core -> os -> access -> heap -> global -> alloc -> std` and compare against baseline:
    - Total on-disk footprint (`contracts` + `theorem` + `typing` + CAS blobs vs existing `Interface` + `.cache`).
    - Cold and warm deserialization/proving wall time and peak RSS.
    - Fail-closed behavior against adversarial reproducers for `C93` (concurrent writers, truncated hash suffix, in-place overwrite), `C104` (pass-through dependency axioms), and `C125` (unmovable stale files).
  - Verify whether per-function incremental verdicts ([`/quest/m2/incremental-per-fn-verdicts.md`](/quest/m2/incremental-per-fn-verdicts.md)) fall out directly as function-granularity manifest entries on the same CAS.
- **Deliverable:**
  - Record measured results and a concrete go/no-go migration plan (either filing scoped implementation quests to replace `interface.rs`/`.oantt` or documenting why incremental compression on the current format wins).

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - open PR `#45` closes immediate `F`-class cache bugs on the current format
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - open PR `#49` hardens current wire readers
- [Bound Bazel output base footprint and avoid custom /tmp output roots](/quest/m1/bound-bazel-output-footprint.md) - Phase 1 Bazel-side dead `.cache` elision (`#60`)
- [Add incremental per-function verdict caching for edited crates](/quest/m2/incremental-per-fn-verdicts.md) - direct consumer of canonical per-function manifest keys
- [Spike resident query-driven proving server and unified JSON-RPC surface](/quest/m2/spike-resident-prover-server.md) - shares immutable CAS blobs in memory across crates

## Hosts

- linux
- x86_64 - benchmarks `library/core..std` proving footprint, wall time, and peak RSS
