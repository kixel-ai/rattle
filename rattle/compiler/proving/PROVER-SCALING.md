# Prover scaling evaluation

This branch ports the proved prover and proof-generation work from
[`cykaan/rattle-tr`](https://github.com/cykaan/rattle-tr). The complete source
commit mapping, Apache-2.0 provenance, and fork-specific adaptations are in
[`NOTICE`](../../NOTICE) and the pull request description.

## Measurements

Direct theorem actions were measured with a process-tree RSS sampler on
x86_64-linux. The aggregate peak includes the compiler and its child
processes.

| target | origin/main | this branch | change |
| --- | --- | --- | --- |
| `library/std` | 122.463 s, 8940.9 MiB | 132.305 s, 8151.2 MiB | -789.7 MiB |
| `bounds/deep` | 7.617 s, 757.7 MiB | 4.917 s, 665.3 MiB | -92.4 MiB |

A representative `//compiler/proving/prover:prover` baseline could not be
built in the measurement window because the detached baseline spent more than
370 seconds compiling external `antt_elab` dependencies. No compiler-level
baseline claim is made.

The existing theorem selector already walks only reached items and filters
private constants in `compiler/proving/prover/src/select.rt`. The incremental
driver already compares touched checked-MIR batches before reusing results in
`compiler/driver/src/back/lasting.rt` and `compiler/driver/src/bodies/kept.rt`.
Those existing mechanisms cover the planned pruning and incremental behavior,
so this branch adds no duplicate subsystem.

## Reproducibility

A seeded bootstrap using `./bootstrap.sh ../.tmp/pre-fix-seed` completed on
x86_64-linux. Stages 4 and 5 were byte-identical. The resulting
`rattle/build/rattle` SHA-256 is
`2e6370229aba2bfeee1a8ee08e8505922aaf139bd348680a6f4b954750d80b1c`.

The final validation commands are:

```text
quest gate bazel build //bazel:checked_linux_logic //library/core //library/os \
  //library/access //library/heap //library/global //library/alloc //library/std
quest gate bazel build //compiler/proving/proof-terms/tests/examples/markers/points/conditional \
  //compiler/proving/proof-terms/tests/examples/markers/points/conditional/uses
quest gate bazel test //compiler:proved //compiler:verdicts
```

The first two commands pass with the rebuilt compiler. The compiler proof run
covers 307 tests and is recorded in the PR validation when it completes. The
conditional `Copy` regression has defining-crate, cross-crate, and reference
control cases and reproduces anthropics/rattle#1795.
