# [S] Deduplicate compiler logic proofs and align Bazel prover thread scheduling

## Goal

Eliminate 3x redundant AnTT checking of `front_logic` (11 libraries) and 2x checking of `backend_logic`'s x86-model libraries (9 libraries) in [`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel), stop physically copying `checked_linux_logic` `.oantt` directories 6 times via `cp -RL` in [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl), align Bazel `cpu:` reservations with actual `--threads` flags (eliminating 2.4x–12x thread oversubscription and applying `_LARGE_THEOREM_THREADS` to large/high-memory compiler targets), make `_RESERVED_LIBRARY_PERCENT` configurable on high-RAM hosts, and remove counterproductive `GLIBC_TUNABLES` in [`rattle/bazel/malloc.bzl`](/rattle/bazel/malloc.bzl).

Non-goals: changing compiler or AnTT proof semantics, eliding per-step `*.cache` directories (owned by [`/quest/m1/bound-bazel-output-footprint.md`](/quest/m1/bound-bazel-output-footprint.md)), adding Bazel `--batch` / `--local_ram_resources` or `resources:memory` on non-prover actions (owned by [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)), or modifying `rattle/build/rattle` (pure Bazel/Starlark change requiring zero compiler bootstrap).

## Plan

- **Chain compiler `rattle_logic` targets ([`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel#L7-L87)):**
  - Set `base = ":front_logic"` on `backend_logic` (listing only the 9 added x86 libraries instead of repeating all 11 `front_logic` libraries) and `base = ":backend_logic"` on `logic` (listing only the 8 added MIR optimizer pass libraries instead of repeating all 20 `backend_logic` libraries).
  - Keep `front_test_logic`, `backend_test_logic`, and `test_logic` ([`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel#L91-L128)) chained off `:front_logic`, `:backend_logic`, and `:logic`.
- **Stop 6x physical `cp -RL` duplication of `checked_linux_logic` ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L310-L316)):**
  - In `_checked_logic_impl`, avoid copying immutable base `.oantt` files 6 times across `front_logic`, `backend_logic`, `logic`, `front_test_logic`, `backend_test_logic`, and `test_logic`: seed `output` using `cp --reflink=auto -al` (with fallback to `cp --reflink=auto -RL`) for immutable base `.oantt` artifacts, and unlink/copy `begun`, `libraries`, and `in-cache` before invoking `rattle logic` so `begin_logic` / `disk::write` ([`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L45-L70)) never mutate a shared hardlink in the base output directory.
  - Preserve plain-file compatibility with [`rattle/bazel/checked.sh`](/rattle/bazel/checked.sh#L46-L70) (`--define checked=record|take` on `//bazel:checked_logic` and `//bazel:checked_linux_logic`, which requires plain files and rejects symlinks).
- **Align Bazel `cpu:` reservations with `--threads` and bound high-RAM compiler threads ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L35-L65), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L125-L130), [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L315), [`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel)):**
  - Today `_prover_action` reserves `cpu:1` (for `checked_logic` with a base and default `threads=1` crates), `cpu:2` (`contracts`, `typing`), or `cpu:5` (`theorem`), while unconditionally passing `--threads 12` (`_PROOF_THREADS = 12`) — a 2.4x–12x oversubscription that causes thread storms when multiple agents or high-core Bazel runs schedule many actions concurrently.
  - Add a public Bazel build setting `//bazel:proof_threads` (e.g. `config.int(flag = True)`, default `0` for auto-aligned scheduling) so multi-agent runs can cap per-action prover threads cleanly, give `_checked_logic_impl` a real `threads` / `cpu:` reservation matching its actual `--threads`, and align `cpu:` reservations with `--threads` across `contracts`, `theorem`, `typing`, `logic`, and `verdict`.
  - Remove the `and not is_compilers` exemption at [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L126) (or apply `_LARGE_THEOREM_THREADS = 4` whenever `is_large` or `proof_megabytes >= 16000` on `theorem`/`verdict`) so the 28 `large = True` compiler crates and 16–21.5 GiB targets (`simplify`, `verified`, `proof_terms`, `rattle`) stop amplifying per-thread RSS at 12 threads.
  - Make `_RESERVED_LIBRARY_PERCENT` ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L59), currently hardcoded `135` to serialize `core`/`std` on 16 GiB machines) configurable (defaulting to `80` unless a low-memory flag is set) so high-RAM multi-agent hosts do not over-reserve `library/core` and `library/std` at 10,665 MB.
- **Remove dead/counterproductive `GLIBC_TUNABLES` ([`rattle/bazel/malloc.bzl`](/rattle/bazel/malloc.bzl#L9)):**
  - Empty or remove `MALLOC_TUNING` (`glibc.malloc.top_pad=67108864:glibc.malloc.hugetlb=1:glibc.malloc.tcache_count=1000`): it is a no-op on the statically linked musl `rattle` binary ([`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L17), using [`rattle/bootstrap/image/allocator.rs`](/rattle/bootstrap/image/allocator.rs)), and on glibc-linked binaries it bloats per-thread arenas by 64 MiB and enables THP, directly contradicting `antt_process_sys::no_huge_pages()` ([`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L116)).
- **Verification:**
  - Confirm `bazel build //library/{core,os,access,heap,global,alloc,std}` and `bazel test //compiler:proved //compiler:verdicts` pass cleanly on `x86_64-linux` with zero new axioms.
  - Confirm `bazel build --define checked=record //bazel:checked_linux_logic` passes [`rattle/bazel/checked.sh`](/rattle/bazel/checked.sh)'s `has_only_files` check and leaves `//bazel:checked_logic`'s metadata files unmodified.
  - Report before/after wall time and disk usage for `bazel-bin/compiler/*logic`, plus peak concurrent OS threads and peak RSS on `//compiler:proved //compiler:verdicts`.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also touches `rattle/bazel/proofs.bzl` and `rattle/bazel/rules.bzl`; coordinate cleanly
- [Bound Bazel output base footprint and avoid custom /tmp output roots](/quest/m1/bound-bazel-output-footprint.md) - sibling Bazel disk-footprint quest (`#60`) also touching `rattle/bazel/proofs.bzl` and `rattle/bazel/BUILD.bazel`
- [Bound antt-facade verification threads and eliminate write-time RSS doubling](/quest/m1/bound-antt-facade-threads-and-write-rss.md) - bounds per-interface `look_for_damage()` OS threads inside `rattle` itself

## Hosts

- linux
- x86_64 - verifies `//library/{core..std}`, `//compiler:proved`, `//compiler:verdicts`, and `--define checked=record`
