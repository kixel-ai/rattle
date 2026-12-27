# Working with this repository

Rattle is a Rust-like language whose contracts and proofs are written in AnTT, a proof assistant. Neither is Rust, Lean or Agda, so read the matching skill before you write any.

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |

The compiler has to be [built from source](rattle/README.md#building-from-source) first, which takes hours. Check for `rattle/build/rattle` before you start that.

## Fork charter & landing gates

`kixel-ai/rattle` is an actively owned fork of frozen `anthropics/rattle` (`3237c1496`), backing [`kixel-ai/rattle2`](https://github.com/kixel-ai/rattle2) (`snek`). We improve the compiler, AnTT, and standard library freely whenever it pays off, under these guardrails:

- **No unproved compiler, library, or logic edits:** Changes to `rattle/compiler/`, `rattle/library/`, or `rattle/logic/` must re-prove every affected downstream crate in `//compiler:proved` and `//compiler:verdicts` (compiler crates depend on `//library/std`), and changes to `rattle/library/` or `rattle/logic/` must also prove all affected standard library crates with zero new axioms or unproved modules. Rebuild `rattle/build/rattle` (e.g. `./bootstrap.sh build/rattle`) whenever AnTT, the compiler, or `rattle/logic/` changes so Bazel proofs do not run with a stale binary.
- **No silent bootstrap breakage:** Any change that prevents a pre-PR `rattle` binary from compiling the new tree (such as adding compiler intrinsics used by `library/core`) must document and verify the exact bootstrap migration sequence in [rattle/bootstrap/README.md](rattle/bootstrap/README.md) and confirm byte-identical stages 4 and 5 on `x86_64-linux`.
- **AnTT invariants:** Keep `overflow-checks = true` in all AnTT builds, preserve `build-static.sh` / `check-static.sh` portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`, and never trade away kernel or cache soundness for speed.
- **Off-x86-64 builds:** Non-x86-64 host executables (`aarch64-linux`, `aarch64-darwin`) are compiled via `rattle2`'s `mir2llvm` + `rattle/bootstrap/build-static.sh`; do not add a verified non-x86-64 ISA backend inside `rattle/compiler/backend`.

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
