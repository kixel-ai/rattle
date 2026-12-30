# Fast compiler rebuilds and the AnTT boundary

On x86-64 Linux, run `./bootstrap.sh --dev [SEED]` from `rattle/` with the
usual [bootstrap prerequisites](../README.md#building-from-source). The default
seed is `build/rattle`. The output is always **`build/rattle-dev`**, an unproved
compiler for local experiments. Supply a trusted compatible executable and use
a trusted local build directory. Keep the seed and inputs fixed while building.
Run only one bootstrap or MIR export at a time in a checkout.

The seed builds the full compiler directly with the baseline backend. Each
crate waits for the preceding one. Cargo defaults to one job and uses the
seeded bootstrap's non-LTO options, with incremental compilation for the
unprofiled image. These are concurrency limits, not a hard memory ceiling.
The driver regenerates sources and mounts. It hashes each crate's source
directory (including generated roots), the seed, driver, shared steps and
ordered dependency keys, and stops if a crate's sources change while it
compiles. It checks the three outputs against their stored
hashes before reuse. If verification fails, remove `build/dev-cache` and
rebuild. A final check requires the linked image to contain the source stamp
of the just-built AnTT CLI before replacing the dev compiler.

For landing and [intrinsic migrations](../bootstrap/README.md), keep the
normal five-stage bootstrap, stage 4/5 byte comparison and full proof gates.
The reference implementation, bootstrap proofs and AnTT overflow checks are
unchanged. Neither the dev binary nor its local cache is evidence of a proof.

To exercise a dev compiler explicitly, select the manual Bazel target. The
default `//bazel:rattle` flag still points at the landing compiler.

```sh
bazel build --//bazel:rattle=//:development //library/core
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

Prefer a worker for further experiments. Keep opaque handles and callbacks
inside one process and send a whole project with its inputs per check.
A production protocol would need bounded decoding, trusted expected source
and executable IDs, and explicit failure on any mismatch. Marshalling each
of the 142 foreign functions separately would expose process-local state
and add many round trips. This spike adds no FFI axioms or wire format.
Neither mechanism justifies changing the trusted path on these results.

The direct backend remains x86-64 Linux only. AArch64 Linux and Darwin keep
MIR export, `mir2llvm` and the existing static library. A native worker on
Linux needs its own ELF build ID, and on Darwin its Mach-O `LC_UUID` and
the system allocator. Only x86-64 Linux was measured. No worker packaging
or changes to the portable static build are included.
