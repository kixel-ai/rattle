# [M] Publish standalone pre-compiled rattle + stdlib GitHub Releases

## Goal

Publish self-contained, pre-compiled per-architecture GitHub Releases on `kixel-ai/rattle` (`x86_64-linux`, `aarch64-linux`, `aarch64-darwin`) containing `bin/rattle`, `bin/antt`, pre-checked `logic/`, proven `stdlib/` (`core`, `os`, `access`, `heap`, `global`, `alloc`, `std` — including `.rti`, `.oantt`, sibling `.rtc`, and matching code artifacts `.rts`/`.rtg`, `.rto`, `.rtb` for each supported build mode), `LICENSE`, `NOTICE`, per-platform third-party `notices/`, `README`, and `SHA256SUMS` (with build provenance attestations) so users can download and run `rattle` directly or drop `bin/rattle` into `rattle/build/rattle` for Bazel without `snek`, Nix, or a multi-hour bootstrap.

Non-goals: forking `rattle2`'s multi-arch compiler/`stdlib.sh` build scripts, adding Windows releases, or claiming formal verification of the `mir2llvm`-compiled non-x86-64 `rattle` executables.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and reprioritized 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ keep [`kixel-ai/rattle#8`](https://github.com/kixel-ai/rattle/issues/8) as a low-priority release-packaging quest reusing `rattle2`/`snek`'s multi-arch pipeline (`snek-v0.3.0` has now shipped across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`, clearing the external wait), and move it to `m5` so low-priority release tarballs never outrank `m3` TCB burn-down (`delete-rust-dialect`, zero stdlib `unproved`, native-Rattle AnTT kernel) or `m4` additive stdlib/FFI work (rejected: leaving `#8` in `m3` ahead of `VISION.md` TCB burn-down; closing `#8` as out-of-scope).

- **Packaging script & release workflow:**
  - Add a packaging script that takes the exact per-platform compiler (`bin/rattle`, `bin/antt`), pre-checked `logic/`, and complete `stdlib/` artifacts produced by `rattle2`'s multi-arch pipeline—including `.rti`, `.oantt`, sibling `.rtc` (`rattle/compiler/cli/rattle/src/build/crates.rt:72`), and build-mode artifacts (`.rts`/`.rtg` for default, `.rto` for baseline, `.rtb` for O3 per `build/jobs.rt:306-319`)—and creates deterministic `rattle-<tag>-<arch>-<os>.tar.zst` archives.
  - Collect per-platform third-party license notices into `notices/` in each archive (reusing [`rattle/bootstrap/notices.sh`](/rattle/bootstrap/notices.sh) on `x86_64-linux` and extending/mirroring it for `aarch64-linux` and `aarch64-darwin` linked Rust/libc/unwinder dependencies).
  - Include `LICENSE`, `NOTICE`, `notices/`, and a concise `README` showing direct CLI and Bazel (`rattle/build/rattle`) usage with zero `snek` or Nix dependency, explicitly documenting what is proven (64-bit Rattle MIR of `core..std` checked by AnTT) vs tested only (`mir2llvm`-compiled non-x86-64 `rattle` binaries and packaging scripts).
  - Publish `SHA256SUMS` and GitHub build provenance attestations alongside each release tag.
  - Evaluate shipping an optional independent-recheck helper alongside [`rattle/bootstrap/recheck/README.md`](/rattle/bootstrap/recheck/README.md) (modeled on [`rattlelang/rattle`](https://github.com/rattlelang/rattle) PRs `#116`/`#117` `recheck/DOWNLOADS.md`) scoped strictly to foreign-free verified artifacts that carry a recheckable verdict (such as `//compiler/cli/verified`—not `bin/rattle`, which links AnTT as foreign code), verified using an independently built `antt` binary rather than the release's own `bin/antt`.
- **Verification:**
  - Extract and smoke-test each platform archive in a clean environment with zero `snek` and zero Nix on `PATH`: confirm `notices/` is populated, verify `SHA256SUMS`, run `bin/antt`, and compile/prove a sample Rattle program directly via `bin/rattle` against the bundled `logic/` and `stdlib/` artifacts across every supported build mode.

## Closes

- [#8](https://github.com/kixel-ai/rattle/issues/8)

## Hosts

- linux
- x86_64 - verifies `x86_64-linux` standalone tarball and Bazel drop-in
- aarch64 - verifies `aarch64-linux` standalone tarball
- macos - verifies `aarch64-darwin` standalone tarball on `mini`
