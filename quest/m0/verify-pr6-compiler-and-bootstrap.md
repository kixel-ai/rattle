# [M] Close PR #6 compiler proof debt and verify clean bootstrap

## Goal

Close the verification gaps left by [PR #6](https://github.com/kixel-ai/rattle/pull/6) (`61b15ed3e`, `feat/core-mir-ops`): run and verify the new Bazel test packages, re-prove all affected downstream compiler crates (`driver`, `cli`, `prover`, and full `//compiler:proved` + `//compiler:verdicts`), and verify a reproducible `./bootstrap.sh` on `x86_64-linux` (stages 4 and 5 byte-identical) with the two-step migration from pre-PR-#6 compilers documented.

Non-goals: adding hardware SHA-NI or PCLMULQDQ codegen to Rattle's x86-64-v3 backend (Rattle's backend runs software implementations; `rattle2`'s `mir2llvm` already handles hardware lowering via `rattle2#491`).

## Plan

PR #6 modified `rattle/compiler/lower`, `rattle/compiler/body`, `rattle/reference`, and `rattle/library/core`, but explicitly noted that (1) downstream compiler crates (`driver`, `cli`, `prover`) were not re-proved, (2) the new `BUILD.bazel` targets were not run under Bazel, and (3) `./bootstrap.sh build/rattle` from a pre-PR-#6 binary fails at commit 2 without a two-step build.

- **Bazel library tests:** Run `bazel test` on the PR #6 and PR #5 test targets:
  - `//tests/library/bits/...`
  - `//tests/library/hints/...`
  - `//tests/library/simd/...`
  - `//tests/programs/allowing/fallible_collections/...`
- **Compiler proofs:** Run `bazel test //compiler:proved //compiler:verdicts` on `x86_64-linux` (specifically covering `driver`, `cli`, and `prover` against the updated `body`/`lower`), fixing any proof or spec breakage without adding axioms or unproved modules.
- **Bootstrap verification & documentation:**
  - Run one clean from-source `./bootstrap.sh` with **no compiler argument** on `x86_64-linux` so stage 1 exercises AnTT + `rattle/reference` (which PR #6 modified) and confirm stages 4 and 5 match byte-for-byte (`diff --recursive --brief build/stage4 build/stage5`).
  - Also verify the two-step migration path starting from a pre-PR-#6 compiler (build stage at `b3c879a96`, then build `HEAD`) and single-step `./bootstrap.sh build/rattle` from a `HEAD` compiler.
  - Document the pre-PR-#6 -> post-PR-#6 bootstrap step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) so future bootstraps from older pinned binaries don't fail mysteriously.

## Hosts

- linux
- x86_64 - Rattle Bazel proofs, compiler verdicts, and self-hosting bootstrap require x86-64 Linux
