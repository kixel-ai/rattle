# [M] Ship decoupled AnTT worker for sub-2-minute edit-to-proof dev loops

## Goal

Decouple AnTT from the statically linked fat-LTO `rattle` binary in dev mode by landing a standalone `antt-worker` child-process boundary (extending PR `#81`'s `./bootstrap.sh --dev` driver), cutting a 1-line `antt/crates/antt-elab` edit-to-`//library/core` rebuild from ~825 seconds (13.7 min) down to `<2 minutes` while enforcing fail-closed `(source_stamp, executable_build_id)` verification against warm caches and keeping the 5-stage byte-identical `stage4 == stage5` static landing bootstrap intact.

Non-goals: replacing the 5-stage `stage4 == stage5` landing gate or `rattle/reference/` stage-1 bootstrap, changing proof semantics or weakening cache/axiom checks, or altering `rattle/bootstrap/build-static.sh` portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ promote PR `#81`'s decoupled AnTT worker follow-up from `m2` into `m1` so AnTT and compiler edits stop paying 14–45 minute rebuild taxes across active PRs, gated on PR `#81` merging first via `## Waiting` so this quest cannot be scheduled before `./bootstrap.sh --dev` lands on `main` and cannot conflict with PR `#81`'s file edits; delete the superseded [`/quest/m2/spike-decouple-antt-and-fast-bootstrap.md`](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) follow-up stub in the same PR once PR `#81` merges (rejected: leaving decoupled AnTT parked in `m2` as a passive measurement stub; dispatching this quest in parallel with open PR `#81`).

- **Protocol & worker boundary ([`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt), [`rattle/compiler/antt-facade/src/`](/rattle/compiler/antt-facade/src/), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Build a coarse-grained, length-framed binary protocol between `rattle` (in worker mode) and a standalone `antt-worker` binary over a pipe/Unix socket, keeping AnTT handles and session state inside the worker process instead of linking fat-LTO `image` on every edit (PR `#81`'s probe confirmed a dynamic library reports the host executable's build ID via `kernel_build()`, making a standalone worker process strictly cleaner and sounder).
  - Bound all wire decoding and allocation to declared project inputs and proof limits; fail closed on malformed, truncated, or oversized frames, unexpected EOF, or non-zero worker exit.
  - Perform handshake verification of both AnTT's source stamp and `antt-worker`'s executable build ID before any cache or artifact lookup, binding both into cache identity and refusing mismatched or stale workers loudly.
- **Dev rebuild integration ([`rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Wire `./bootstrap.sh --dev` (from PR `#81`) to compile `antt-worker` without fat-LTO/PGO (`lto=false`, `codegen-units=16`, preserving `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true`) so 1-line AnTT edits rebuild only `antt-worker` without relinking `rattle-dev`.
  - Keep `./bootstrap.sh` / `./bootstrap.sh <seed>` 5-stage byte-identical `stage4 == stage5` static builds completely unchanged for landing gates and releases.
- **Verification & measurements:**
  - Measure and record before/after wall time for a 1-line edit to `antt/crates/antt-elab` → `//library/core` and `//library/std` proof, per-proof-step transport overhead vs the static PGO image, and peak cgroup RSS.
  - Verify negative tests: stale `antt-worker` binary, mismatched source stamp, truncated/malformed worker response, and mid-proof worker crash all fail closed with zero warm-cache poisoning.
  - Verify byte-identical verdicts and axiom reports between worker mode and static `build/rattle` on `//library/core` and `//library/std`; delete the superseded [`/quest/m2/spike-decouple-antt-and-fast-bootstrap.md`](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) follow-up stub left by PR `#81`; run seeded `./bootstrap.sh <seed>` (stages 4 == 5) and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) plus `bootstrap-static` on Linux and macOS.

## Waiting

- kixel-ai/rattle: PR `#81` (`quest/m2/spike-decouple-antt-and-fast-bootstrap`) merged so `./bootstrap.sh --dev` exists on `main` without colliding on `rattle/bootstrap.sh` and `rattle/bootstrap/steps.sh` (verify via `gh pr view -R kixel-ai/rattle 81 --json state --jq .state` returning `MERGED`)

## Related

- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) - open non-draft PR `#81` lands `./bootstrap.sh --dev` and leaves the worker follow-up stub (retire that `m2` stub once PR `#81` merges)
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - sibling `m1` verification and kernel-assertion quest
- [Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) - open PR `#131` aligns `rattle version` and `SOURCE_HASH` with AnTT source stamps

## Hosts

- linux
- x86_64 - benchmarks edit-to-proof turnaround, worker verdict parity, and `//compiler:proved` / `//compiler:verdicts`
- macos - verifies `build-static.sh` / `check-static.sh` portability remains intact
