# [M] Spike resident query-driven proving server and unified JSON-RPC surface

## Goal

Prototype and benchmark a single-process resident `rattle prove --graph` / JSON-RPC proving server that loads `checked_logic` and shared immutable contract/interface arenas once across a crate graph, evicts per-function elaborator/proof-term arenas once the kernel admits each function, and exposes one structured JSON-RPC protocol unifying incremental builds, per-function proving, `contract-list`, and structured diagnostics—proving whether it beats Bazel's stateless 4-process-per-crate pipeline on wall time, peak cgroup RSS, and agent/snek ergonomics.

Non-goals: replacing Bazel for hermetic CI verdicts in this spike, colliding with open PRs `#52` (`weak-contract-lints-and-json-cli.md`), `#55` (`prover-memory-scaling-and-gat-proofs.md`), or `#62` (`bound-build-memory.md`), or weakening any verdict soundness guarantee.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ run a time-boxed spike for a resident multi-crate proving server + unified JSON-RPC protocol alongside `m2` PRs (`#52`, `#55`, `#62`) via `## Related` links so `snek` (`rattle2`) and coding agents get a clean, memory-bounded proving driver without fighting Bazel's JVM cgroup/process boundaries (rejected: keeping proving exclusively as stateless per-step Bazel actions; superseding PR `#52`/`#55`/`#62`).

- **Problem grounded in the tree ([`/rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt), [`/rattle/compiler/cli/rattle/src/build/incremental.rt`](/rattle/compiler/cli/rattle/src/build/incremental.rt), [`/rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl), [`/rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl)):**
  - Unproved builds already have an in-process incremental server (`rattle build --incremental`), while proved builds spawn 3–4 cold processes per crate (`contracts`, `theorem`, `typing`, `verdict`), re-deserializing `checked_logic` + transitive contracts each time and calling `std::mem::forget` on exit (`proofs.rt:390-391`), peaking at ~26.9 GiB RSS on `//compiler/cli/rattle` (`proof_megabytes = 21500`) and clashing with Bazel's daemon cgroup (`#58`, `#61`).
  - Meanwhile `dev.bzl` wraps trials in a bash/`flock` script spawning raw `$(nproc)` threads, and `incremental.rt`'s plain `ok`/`failed` stdout protocol forced PR `#52` to forbid `--diagnostic-format json` with `--incremental`.
- **Spike prototype scope:**
  - Build a prototype `rattle prove --graph crates.json` (and optional `--rpc` stdin/stdout JSON-RPC loop reusing the schema from PR `#52` if landed) that:
    1. Loads `checked_logic` once into a shared read-only session in a single process with explicit `--threads` and memory-budget caps.
    2. Proves `library/core -> os -> access -> heap -> global -> alloc` in dependency order while sharing loaded contract/interface state in memory across crates.
    3. Tests dropping per-function elaborator/proof-term arenas after kernel admission (instead of leaking until exit) and re-proving a single edited function in `alloc` without restarting the process.
- **Measurements & pass criteria:**
  - Measure on `x86_64-linux`: (1) cold multi-crate wall time and cgroup `memory.peak` vs Bazel `contracts`+`theorem`+`typing`, (2) warm single-function edit-to-proved latency vs `bazel run //...:foo.dev`, and (3) exact verdict/axiom equivalence against cold `--no-cache` Bazel runs.
  - Record concrete recommendations for `snek` integration (`kixel-ai/rattle2`) and file follow-up implementation quests if the spike demonstrates material RSS/latency wins.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` bounds current Bazel/Cargo/bootstrap memory
- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - open PR `#55` reduces single-process prover RSS
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - open PR `#52` defines initial JSON diagnostic and `contract-list` schemas
- [Add incremental per-function verdict caching for edited crates](/quest/m2/incremental-per-fn-verdicts.md) - complementary on-disk per-function cache
- [Spike immutable CAS and manifest store for AnTT cache and Rattle interfaces](/quest/m2/spike-cas-manifest-cache.md) - complementary immutable storage layer

## Hosts

- linux
- x86_64 - benchmarks multi-crate proving wall time, warm edit latency, and cgroup `memory.peak`
