# Working with this repository

Read [VISION.md](VISION.md) for direction and [rattle/bootstrap/README.md](rattle/bootstrap/README.md) for bootstrap stages, cache reuse, and seed migrations.

Rattle is a Rust-like language whose contracts and proofs are written in AnTT (neither is Rust, Lean, or Agda). Read the matching skill before writing either:
- `.rt` files, `specs/`, `proofs/`: [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then [skills/antt/SKILL.md](skills/antt/SKILL.md)
- `.antt` files: [skills/antt/SKILL.md](skills/antt/SKILL.md)

## Fast loop & bootstrapping

- **Avoid unseeded `./bootstrap.sh` from scratch (4–6 h)** unless testing stage-1/reference bootstrap or no cache/seed exists. In a fresh worktree without `rattle/build/rattle`, set `RATTLE_COMPILER_CACHE` and run `./bootstrap.sh --from-cache` (never verifies seed migration or stage 4/5 equivalence), or seed a full 5-stage bootstrap from a verified binary: `cd rattle && ./bootstrap.sh /abs/path/to/seed-rattle` (~45 min).
- **Iterate fast:** `quest test --tier pr` (reuses cached `build/rattle` for `library/`-only diffs, builds 1-stage `build/rattle-dev` for `compiler/`/`logic/`/`antt/` diffs, and proves affected Bazel targets), `bazel run //PKG:NAME.dev -- --only PREFIX`, `rattle build --unproved`, and `cargo test` / `antt/devloop.sh <crate>`.
- **Keep stamps fresh:** `scripts/rattle-proofs.sh` enforces fail-closed AnTT/compiler/logic stamps automatically, while direct `bazel run`/`test` does not (defaulting to `//:bootstrapped` and `@antt_src//:antt`). Match `quest test --tier pr`'s `compiler=` mode: pass `--//bazel:rattle=//:development` after `./bootstrap.sh --dev`, default `//:bootstrapped` after cache/5-stage bootstrap, and `--//bazel:antt=//:built_antt` when `build/cargo/release/antt` exists.

## Landing gates (fail closed)

Verification tiers live in `quest.toml` (`pr`, `gate` / `just ci`, `nightly` 5-stage O3 PGO bootstrap). Zero unproved modules or new axioms.

- **AnTT changes:** Run `antt/devloop.sh --landing` (full `antt/devloop.sh` for cache/concurrency/kernel/limit edits) + `rattle/bootstrap/check-static.sh` on Linux and macOS. Keep `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` in every AnTT Cargo profile.
- **Bootstrap migrations:** Touching `rattle/bootstrap.sh`, `rattle/bootstrap/**`, `rattle/reference/**`, `rattle/compiler/cli/**`, `rattle/compiler/lower/src/{built_in.rt,emitter*}`, `rattle/library/core/src/intrinsics*`, or `rattle/third_party/*/{bootstrap,reference,compiler/cli}/**` requires a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical stages 4/5 on `x86_64-linux` (enforced by `scripts/rattle-proofs.sh`) and migration notes in [rattle/bootstrap/README.md](rattle/bootstrap/README.md).
- **Off-x86-64 host builds:** Keep `rattle/bootstrap/export-compiler-mir.sh`, `build-static.sh`, and `check-static.sh` green across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` for `kixel-ai/snek`'s `mir2llvm` pipeline.

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
