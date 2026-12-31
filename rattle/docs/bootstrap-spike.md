# Fast compiler rebuilds and the AnTT boundary

On x86-64 Linux, run `./bootstrap.sh --dev [SEED]` from `rattle/` with the
usual [bootstrap prerequisites](../README.md#building-from-source). The default
seed is `build/rattle` (falling back to a verified seed in `RATTLE_COMPILER_CACHE`
when set). The output is always **`build/rattle-dev`**, an unproved compiler for
fast iteration and non-bootstrap PR/queue proof runs. Supply a trusted compatible
executable and use a trusted local build directory. Keep the seed and inputs fixed
while building. Run only one bootstrap or MIR export at a time in a checkout.

The seed builds the full compiler directly with the baseline backend, compiling
ready crate objects in a memory-bounded worker pool (`RATTLE_DEV_JOBS`, computed
by `scripts/build-jobs.sh`) once their interfaces finish. Both the helper
`antt-dev` CLI and the unprofiled `image` binary build inside one shared
incremental Cargo workspace (`build/cargo/dev-image` +
`${RATTLE_DEV_CARGO_TARGET_DIR:-build/cargo/dev}`) with memory-bounded
`CARGO_BUILD_JOBS` and the seeded bootstrap's non-LTO options so `antt-elab`
compiles once instead of twice. These are concurrency limits, not a hard memory
ceiling. The driver always regenerates sources (`antt nf --whole --no-cache`) and
mounts fresh. It hashes each crate's source directory (including generated roots),
the seed content (independent of path so opt-in `RATTLE_DEV_CACHE` shares hits
across worktrees), driver, shared steps and ordered dependency keys, and stops if
a crate's sources change while it compiles. It checks the three outputs against
their stored hashes before reuse. If verification fails, remove `build/dev-cache`
and rebuild. A final check requires the linked image to contain the source stamp
of the just-built AnTT CLI before replacing `build/rattle-dev`, and records
`build/rattle-dev.image-hash` only if image inputs remained unchanged across the
build.

Per the 2026-12-30 tiered verification policy ([`VISION.md`](../../VISION.md),
[`.github/workflows/queue-build.yml`](../../.github/workflows/queue-build.yml)),
`scripts/rattle-proofs.sh` uses `build/rattle-dev` (`--//bazel:rattle=//:development`)
for compiler/logic/AnTT changes in `pr` and batched `quest-land` `gate` runs,
while keeping the full five-stage `stage4 == stage5` bootstrap for
bootstrap/reference/CLI/intrinsic migrations and nightly `main` runs. The
reference implementation, bootstrap proofs, `overflow-checks = true`, and
`package.antt-appendvec.debug-assertions = true` are unchanged. Neither the dev
binary nor its local cache is evidence of a proof.

The `gate` tier passes `--optimize --reuse-image-cache`. `--optimize` compiles the
crates as stage 4 does, at `-O3` with the checked-in profile, because the full
suite then proves several times faster (see [the measurements](#follow-up-an-o3-compiler-for-the-merge-queue-2026-12-31)).
`build/rattle-dev.image-hash` covers the mode, so neither kind passes for the
other. `--reuse-image-cache` links the profiled AnTT image that a five-stage
bootstrap put into `RATTLE_COMPILER_CACHE/image`, if it was made of the same
sources, shims and imports. It checks the file's SHA-256 and AnTT source stamp,
and otherwise builds the image. `./bootstrap.sh --reuse-image-cache SEED` does
the same for the gate's five-stage runs. Without that option no bootstrap reads
the image cache, so nightly and local runs always build AnTT's image from source.

To exercise a dev compiler explicitly, select the manual Bazel target (and add
`--//bazel:antt=//:built_antt` to reuse `build/cargo/release/antt` instead of
recompiling `@antt_src`). The default `//bazel:rattle` flag still points at the
landing compiler.

```sh
bazel build --//bazel:rattle=//:development --//bazel:antt=//:built_antt //library/core
```

## Measurements

Shared x86-64 Linux host, 2026-12-28. The build trials used eight CPUs by
affinity and four Cargo jobs (`CARGO_BUILD_JOBS=4`; the driver's default
is one). Timings exclude queueing. Peak is cgroup v2
`memory.peak`, including charged file cache, so it bounds resident memory
but is not process RSS. The source edits were single comment lines.

| Operation | Wall time | Peak GiB |
|---|---:|---:|
| Seeded normal bootstrap after editing `compiler/cli/rattle/src/main.rt`, stopped after the stage 2 image | ≥1,794 s | 6.73 |
| Initial direct build, 209 crates, AnTT CLI already built | 542 s | 6.15 |
| Five incremental edits to the same file | 13, 11, 13, 16, 16 s | 1.03–1.65 |
| Direct build after editing `antt/crates/antt-elab/src/lib.rs` | 825 s | 6.65 |
| Final driver, cold crate cache and warm Cargo dependencies | 136 s | 1.54 |
| Final driver, identical output on immediate repeat | 67 s | 1.85 |

The first trials preceded adding mount generation to the dev path. Each CLI
edit rebuilt just the source hash, CLI and executable crates, and changed the
compiler stamp in a fresh interface. Edits near the bottom of the graph can
invalidate all crates. The initial compiler trial met the ten-minute target.
The AnTT edit missed two minutes even before proving. Cargo spent 392 s on
the CLI and 369 s on the image, compiling the elaborator twice.

No worker or shared-library rebuild was measured after the AnTT edit. The
static image alone spent 369 seconds compiling in that trial, so a design
that still rebuilds the image cannot meet two minutes. The worker and library
probe below measured request overhead only and does not establish a decoupled
rebuild-and-reprove turnaround.

### Proving core

Separate Bazel workspaces ran `bazel --batch build //library/core` with eight
jobs. These are action durations from the Bazel profiles. Both compilers used
the baseline backend. The stage 2 image used the checked-in profile and
the CLI comment, the direct image the elaborator comment.

| Static image | Contracts | Theorem | Typing | Wall | Peak GiB |
|---|---:|---:|---:|---:|---:|
| Stage 2 with PGO | 227.2 s | 520.2 s | 20.8 s | 850 s | 12.12 |
| Development | 151.7 s | 445.8 s | 22.2 s | 631 s | 11.12 |

The dev run resumed after an interrupted attempt, with ten action hits and
all three proof steps rerun. The PGO run started cold. Host load also varied.
The 825 s rebuild plus 631 s reproof cost 1,456 s across those runs. These
measurements establish scale only, not a causal speedup from disabling PGO.

### Worker or shared library

A throwaway native Rust build exposed the same facade through an executable
reading one bundle on stdin and a `cdylib` called in process. Each request
checked the [static fixture](../bootstrap/image/static/lib.rs) declaration
in a fresh cache and called `public_functions` on every NUL-separated AnTT
source in the crate's specs and proofs. Six alternating trials returned the
same file and name counts. The medians include process startup and copying
on the worker side, with the library already loaded.

| Bundle | Files | Public names | Worker | Shared library |
|---|---:|---:|---:|---:|
| core | 975 | 10,512 | 729 ms | 737 ms |
| std | 533 | 6,665 | 725 ms | 692 ms |

This measures transport plus parsing and one small check. The prototype
did not run whole proofs through either boundary. Per-proof overhead for
those designs remains unknown. Both rejected deliberately mismatched
identities before checking. The worker compared the expected Cargo source
stamp and executable ELF build ID to `kernel_build()`. In the library,
that function reported the **host executable's** build ID. The harness had
to check the library ELF ID separately. Shipping a loader would also require
including that ID in the cache identity before any artifact lookup.

*(Historical note — superseded by the 2026-12-31 retirement verdict below once
the shared Cargo workspace cut `image` linking from 369 s to 1.20–2.55 s.)*
At the time of this probe, a worker looked preferable to a shared library if
further decoupled experiments were run: keeping opaque handles and callbacks
inside one process and sending a whole project with its inputs per check avoided
exposing process-local state across 142 marshalled foreign functions, though a
production protocol would have needed bounded decoding, trusted expected source
and executable IDs, and explicit failure on any mismatch. This spike added no
FFI axioms or wire format, and neither mechanism justified changing the trusted
path.

The direct backend remains x86-64 Linux only. AArch64 Linux and Darwin keep
MIR export, `mir2llvm` and the existing static library. A native worker on
Linux needs its own ELF build ID, and on Darwin its Mach-O `LC_UUID` and
the system allocator. Only x86-64 Linux was measured. No worker packaging
or changes to the portable static build are included.

## Follow-up: Single-target incremental workspace (2026-12-30)

`rattle/bootstrap-dev.sh` was subsequently updated to build both the helper
`antt-dev` CLI and the static `image` binary inside one shared incremental
Cargo workspace (`build/cargo/dev-image` + `${RATTLE_DEV_CARGO_TARGET_DIR:-build/cargo/dev}`),
compile Rattle crate objects in a memory-bounded worker pool (`scripts/build-jobs.sh`),
default `CARGO_BUILD_JOBS` dynamically from cgroup/host RAM, and support opt-in
content-addressed `RATTLE_DEV_CACHE` sharing across worktrees (keyed by seed content
hash rather than path). `overflow-checks = true` and
`package.antt-appendvec.debug-assertions = true` remain unchanged, and
`generate_sources_dev` always runs `antt nf --whole --no-cache` fresh.

Measured on `azure-x64` (`x86_64-linux`, shared host under active load,
`RATTLE_DEV_JOBS=8`). Peak GiB is cgroup v2 `memory.peak` from a dedicated
`systemd-run --user --scope -p MemoryAccounting=yes` scope per trial (same
metric as the 2026-12-28 table above):

| Operation | `CARGO_BUILD_JOBS` | Wall time | Peak GiB | Notes |
|---|---:|---:|---:|---|
| Cold `bootstrap-dev.sh` (0/209 crate hits, cold `dev` Cargo target) | 8 | 496 s | — | 368 s cold `antt-dev`, ~66 s 209 crates at `jobs=8`, **1.92 s** `image` link (down from 369 s duplicate `antt-elab`) |
| Warm repeat `bootstrap-dev.sh` (209/209 crate hits) | 8 | 68 s | — | 0.05 s `antt-dev`, 0.12 s `image` link, fresh `Print.antt` |
| Warm 1-line edit to `antt/crates/antt-elab/src/lib.rs` (209/209 crate hits) | 4 | **375 s** | **6.08** | 308 s incremental `antt-dev`, **1.20 s** `image` link (vs 825 s / 6.65 GiB prior) |
| Warm 1-line edit to `antt/crates/antt-elab/src/lib.rs` (209/209 crate hits) | 1 | **873 s** | **4.78** | 826 s serial `antt-dev` (includes brief Cargo package-cache lock wait), **2.45 s** `image` link |
| Warm 1-line edit to `antt/crates/antt-elab/src/lib.rs` (209/209 crate hits) | 8 | **315 s** | — | 242 s incremental `antt-dev`, **1.86 s** `image` link |
| 1-line edit to `rattle/compiler/limits/src/lib.rt` (new seed, 209 crates cold, warm `dev` Cargo target) | 8 | ~120 s | — | **2.55 s** `image` link; repeat with unchanged sources hits `local exact rattle-dev` in 0 s |

**Verdict for `decoupled-antt-worker` (retired 2026-12-31):** Eliminating the
duplicate `antt-elab` compilation cut the `image` link from 369 s to **1.20–2.55 s**
and halved the paired `CARGO_BUILD_JOBS=4` warm 1-line `antt-elab` edit from
**825 s (6.65 GiB)** to **375 s (6.08 GiB)** (315 s at `jobs=8`; 873 s / 4.78 GiB
at `jobs=1`). Because the remaining ~4–5 minutes on a 1-line `antt-elab` edit is
inside `rustc` compiling `antt-elab` itself — which an out-of-process worker must
also compile — decoupling AnTT behind a 126-FFI binary IPC protocol would save
only a few seconds of link time and was retired rather than built. For Rattle
compiler edits (no AnTT change), `bootstrap-dev.sh` already runs in seconds to
~2 minutes without a worker protocol.

## Follow-up: An O3 compiler for the merge queue (2026-12-31)

The `gate` tier used to prove the full suite with the baseline `rattle-dev`. Both
compilers below come from `e91f3afe7`, and each proved the gate's whole target set
once on `azure-x64`, a shared host under load, with `--remote_cache= --disk_cache=`,
an empty output base, `--jobs=32` and 32 local CPUs. Both ran 4,263 processes and
passed all 320 tests. Peak GiB is the cgroup's `memory.peak`, with file cache.

| Compiler | Wall time | CPU time | Peak GiB |
|---|---:|---:|---:|
| Baseline crates, unprofiled image | 6,171 s | 74,333 s | 54.1 |
| O3 crates, profiled image | **1,547 s** | **27,370 s** | 63.1 |

CPU time depends less on the host's load than wall time does, and it fell 2.7 times.

With the image in the cache and AnTT's CLI built, `bootstrap-dev.sh --optimize
--reuse-image-cache` takes 131 s from an O3 seed at `RATTLE_DEV_JOBS=32`, where its
processes held 1.5 GiB of anonymous memory, and 200 s at 8. Building the baseline
compiler from nothing took 610 s. From a baseline seed at 8 jobs, `--optimize` took
2,756 s, so the gate's seeds have to be O3 builds, as the cache's are.

When AnTT changes, the cache has no image for it, and the gate builds one. Thin
LTO doesn't pay for that. These proved `//library/core:core` and
`//compiler/resolve:resolve_test`, one run each, with the same O3 crates:

| Image | Cold build | Wall time | CPU time |
|---|---:|---:|---:|
| Fat LTO and profile (`build_image`) | 1,297 s | 429 s | 3,027 s |
| No LTO (`bootstrap-dev.sh`) | shared with `antt-dev` | 518 s | 3,621 s |
| Thin LTO, 16 units | 484 s | 590 s | 4,056 s |

The load differed between these runs, so they don't show that thin LTO is slower,
only that it gains nothing near its 484 s.
