# Working with this repository

Read [VISION.md](VISION.md) when weighing direction, architecture, or deletions.

Rattle is a Rust-like language whose contracts and proofs are written in AnTT. Neither is Rust, Lean, or Agda — read the matching skill before writing either:

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |

## Fast loop & bootstrapping

- **Never run unseeded `./bootstrap.sh` from scratch (4–6 h) unless testing stage-1/reference bootstrap.** In a fresh worktree where `rattle/build/rattle` is absent, first reuse `RATTLE_COMPILER_CACHE` (see [rattle/README.md](rattle/README.md#building-from-source)) or seed from an existing verified `build/rattle`: `cd rattle && ./bootstrap.sh /abs/path/to/seed-rattle` (~45 min).
- **Iterate fast before full gates:** use `bazel run //PKG:NAME.dev -- --only PREFIX` for Rattle proof loops, `rattle build --unproved` for quick experiments, and targeted `cargo test` / `antt/devloop.sh <crate>` for AnTT edits.
- **Rebuild `rattle/build/rattle` whenever `antt/`, `rattle/compiler/`, or `rattle/logic/` changes** before running Bazel proofs, so proofs never run on a stale binary.

## Landing gates (fail closed)

`quest test --tier gate` (`just ci`) runs [quest.toml](quest.toml), which is currently a **minimum** floor — do not treat green `quest.toml` alone as sufficient when your change reaches un-gated surfaces:

- **Zero unproved edits or new axioms:** Changes to `rattle/compiler/`, `rattle/library/`, or `rattle/logic/` must prove every affected `//library/*` crate, `//compiler:proved`, `//compiler:verdicts`, and any touched `//compiler:runs` / `//tests/...` targets with zero new axioms or `unproved` modules. Watch out for `proves_on_build = False` crates (where plain `bazel build` skips proofs — run the `*_test` / `verdict_test` target explicitly until removed).
- **AnTT changes:** Run `antt/devloop.sh --landing` (or full `antt/devloop.sh` for cache, concurrency, kernel, or limit edits — `[tests.antt-tests]` in `quest.toml` only runs a small subset) plus `rattle/bootstrap/check-static.sh` on Linux and macOS. Preserve `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` in every AnTT Cargo profile until asserted mechanically in `antt-judge` and `antt-appendvec`.
- **Bootstrap migrations:** Any change that prevents a pre-PR `rattle` binary from compiling the new tree (new `core` intrinsics, CLI flag breaks) must verify a real pre-PR seed migration, document the exact steps in [rattle/bootstrap/README.md](rattle/bootstrap/README.md), and confirm byte-identical stages 4 and 5 on `x86_64-linux`.
- **Off-x86-64 host builds:** Keep `rattle/bootstrap/export-compiler-mir.sh`, `build-static.sh`, and `check-static.sh` green across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` for `rattle2`'s `mir2llvm` pipeline.
- **Prefer mechanical checks and ruthless pruning:** Turn recurring invariants into compiler errors, kernel assertions, or `quest.toml` gates instead of adding prose here; delete dead layers rather than adding compatibility shims.

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
