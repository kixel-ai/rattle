# [M] Publish standalone pre-compiled rattle + stdlib GitHub Releases

## Goal

Publish self-contained, pre-compiled per-architecture GitHub Releases on `kixel-ai/rattle` (`x86_64-linux`, `aarch64-linux`, `aarch64-darwin`) containing `bin/rattle`, `bin/antt`, pre-checked `logic/`, and proven `stdlib/` (`core`, `os`, `access`, `heap`, `global`, `alloc`, `std` `.rti`/`.oantt` artifacts), `LICENSE`, `NOTICE`, `README`, and `SHA256SUMS` (with build provenance attestations) so users can download and run `rattle` directly or drop `bin/rattle` into `rattle/build/rattle` for Bazel without `snek`, Nix, or a multi-hour bootstrap.

Non-goals: forking `rattle2`'s multi-arch compiler/`stdlib.sh` build scripts, adding Windows releases, or claiming formal verification of the `mir2llvm`-compiled non-x86-64 `rattle` executables.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ keep [`kixel-ai/rattle#8`](https://github.com/kixel-ai/rattle/issues/8) as a low-priority final-milestone quest waiting on `rattle2`'s multi-arch pipeline so standalone packaging reuses the exact same compiler and `stdlib` artifacts (rejected: closing `#8` as out-of-scope).

- **Packaging script & release workflow:**
  - Add a packaging script that takes the exact per-platform compiler (`bin/rattle`, `bin/antt`) and pre-checked `logic/` + `stdlib/` artifacts produced by `rattle2`'s multi-arch pipeline and creates deterministic `rattle-<tag>-<arch>-<os>.tar.zst` archives.
  - Include `LICENSE`, `NOTICE`, and a concise `README` showing direct CLI and Bazel (`rattle/build/rattle`) usage with zero `snek` or Nix dependency, explicitly documenting what is proven (64-bit Rattle MIR of `core..std` checked by AnTT) vs tested only (`mir2llvm`-compiled non-x86-64 `rattle` binaries and packaging scripts).
  - Publish `SHA256SUMS` and GitHub build provenance attestations alongside each release tag.
- **Verification:**
  - Extract and smoke-test each platform archive in a clean environment with zero `snek` and zero Nix on `PATH`: run `bin/rattle` and `bin/antt` against a sample Rattle program using the bundled pre-checked `logic/` and `stdlib/`, and verify `SHA256SUMS`.

## Closes

- https://github.com/kixel-ai/rattle/issues/8

## Waiting

- kixel-ai/rattle2: multi-arch `snek` compiler and `stdlib.sh` build pipeline stabilized across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` (verify via `gh release list -R kixel-ai/rattle2` for `snek-v0.3.0` or equivalent multi-arch release artifacts)

## Hosts

- linux
- x86_64 - verifies `x86_64-linux` standalone tarball and Bazel drop-in
- aarch64 - verifies `aarch64-linux` standalone tarball
- macos - verifies `aarch64-darwin` standalone tarball on `mini`
