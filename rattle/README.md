# Rattle

This folder contains the Rattle language: its compiler, program logic, standard library and examples. If you are new to Rattle, build the compiler below and then read [the guide](docs/GUIDE.md).

## How it works

- **Contracts**: Functions declare `requires` and `ensures` contracts written in AnTT. The compiler turns each function into proof obligations, discharges the routine ones from the borrow checker, and leaves the rest to a tactic or [handwritten proof](docs/BY_HAND.md).
- **Verified unsafe code**: `unsafe` blocks are verified along with everything else, so a verified program without foreign code has no undefined behavior.
- **A Rust dialect**: Rattle supports a Rust dialect, similar to how Rust handles editions. You can start from [ordinary Rust](tests/dialect/README.md) without contracts and get memory safety proofs, often without manual proof effort.
- **A verified backend**: Proofs are about MIR, the compiler's intermediate representation, and [the backend's theorem](compiler/backend/refinement/README.md) carries them down to the executable for programs without foreign code. The front end, which lowers source to MIR, is proven memory safe apart from its calls into AnTT, but we trust it to be correct.
- **Self-hosting**: The compiler is written in Rattle and [bootstraps from AnTT](#bootstrapping).

## Bootstrapping

The Rattle compiler is written in Rattle, so something else has to compile it first. We use AnTT for this, which means that you can [build the whole toolchain from source](#building-from-source) without a prebuilt Rattle binary.

1. **Build AnTT**: Cargo builds AnTT, which can run programs as well as check proofs. This currently trusts the production implementation of AnTT in Rust.
2. **Build a first compiler**: AnTT runs a small Rattle compiler that is itself written in AnTT, with a reference front end and a simple, verified backend. This compiles the real compiler's source into an executable.
3. **Self-host**: The compiler then rebuilds itself multiple times, ending with two O3 builds that must match byte for byte.

The final `rattle` executable is not verified, since it statically links AnTT and we build it without checking proofs. To avoid trusting it to check its own backend, we also [recheck those proofs](bootstrap/recheck/README.md) with AnTT alone. See [the bootstrap's README](bootstrap/README.md) for each stage and what is trusted.

## Limitations

Rattle's built-in verified machine-code backend (`x86-model`), 5-stage bootstrap, `std`'s OS syscall layer, and whole-program verdicts currently support x86-64 Linux only. For multi-platform proving (x86-64 Linux, ARM64 Linux, ARM64 macOS) and compilation of portable 64-bit MIR via `mir2llvm` (native libraries across 64-bit Linux, Apple, Android, and Windows; hosted executables; and `wasm32`, where 32-bit targets rely on runtime overflow checks rather than the 64-bit verdict) and `mir2rs` (Rust crates), see [`kixel-ai/snek`](https://github.com/kixel-ai/snek). The language and standard library are [incomplete](docs/GUIDE.md#what-is-missing).

A verified program can still abort by running out of stack or heap, and the backend's theorem allows a stack overflow at any call. [The threat model](docs/THREAT_MODEL.md) enumerates the trusted base and lists known holes.

## Getting started

You will need x86-64 Linux with AVX2, 16 GiB of memory, about 10 GB of disk, network access, gcc, and [Bazelisk](https://bazel.build/install/bazelisk) installed as `bazel`. [Build the compiler from source](#building-from-source), which takes four to six hours and also needs rustup and 32 GiB of memory, and then run the following from this folder.

```sh
echo hello | bazel run //tests/programs/cat   # prove a program that copies its input, and run it
bazel test //tests/runner/stack:stack_test    # run a crate's #[test] functions
```

The first build checks the logic and standard library, which takes about 5 minutes on 12 cores. See [`tests/outside`](tests/outside) for how to use Rattle from your own Bazel module.

### Developing with Nix

From the repository root, run `nix develop` for Bazelisk (also available as
`bazel`) and the Rust nightly pinned by [AnTT](../antt/rust-toolchain.toml).
The shell includes LLVM tools and, on x86-64 Linux, the musl target, so you can
skip the rustup setup below. It keeps the host C compiler on Linux and macOS.
The merge queue runs `just ci` with `nix develop`, which proves nothing. Local
PR checks run `quest test --tier pr`, and `nightly.yml` proves what has landed.

On NixOS, use `rattle-fhs` for the Linux filesystem paths that bootstrap and
Bazel's sandbox need. Run Quest on the host so it can start its systemd scopes.
The build and proof tasks enter FHS automatically on NixOS, including when
you run Quest outside the dev shell. Other Linux distributions and macOS run
those commands directly.

On NixOS, always run Bazel through `rattle-fhs`. A Bazel server started outside
it keeps running there, and later commands reuse it. If you started one, run
`bazel shutdown` first.

```sh
# From the repository root
nix develop
quest test --only bootstrap-static
cd rattle
rattle-fhs -- bazel build //library/core   # after building the compiler
```

For a single command without entering the dev shell, run
`nix run .#fhs -- <cmd>` from the repository root, for example
`nix run .#fhs -- bash -c 'cd rattle && bazel --version'`.
With no arguments, `rattle-fhs` opens a shell. It keeps your Cargo configuration
and mbx setup, reads the host's `/etc/bazel.bazelrc` when present, and uses
Bazel's normal cache under `~/.cache/bazel`.

## Building without proofs

`rattle build --unproved` skips all proofs, which is the fastest way to iterate. Rattle makes no guarantees for these builds, and even safe code can corrupt memory.

```sh
bazel build --output_groups=code //library/{core,os,access,heap,global,alloc,std}
build/rattle build --unproved --crate-name bank --output build/bank \
    --library-crates core,os,access,heap,global,alloc,std \
    $(for c in core os access heap global alloc std; do echo $c=bazel-bin/library/$c/$c.rti; done) \
    bank=tests/first_programs/bank/src/main.rt,core,std
build/bank
```

## Building from source

Bootstrapping the compiler takes four to six hours on 12 cores with 32 GiB of memory. You will need [rustup](https://rustup.rs), network access, Bash 4.4 or later, the GNU command line tools (coreutils 8.31 or later), and the x86 model in `../x86-model`. Then run:

```sh
(cd ../antt && rustup target add x86_64-unknown-linux-musl)
./bootstrap.sh
```

This builds AnTT with Cargo, uses AnTT to build a first compiler, and then rebuilds the compiler with itself four times, checking that the last two builds match byte for byte. The result is in `build/rattle`. A healthy run can be silent for an hour, and it prints a harmless note that some functions aren't compiled. After editing the compiler or the logic, run `./bootstrap.sh build/rattle` to rebuild from your existing compiler in about 45 minutes. A compiler that is older than the source may [need an extra step](bootstrap/README.md#migrating-from-an-older-compiler).

For fast 1-stage iteration (used automatically by `quest test --tier pr` and non-bootstrap `quest-land` batches), run `./bootstrap.sh --dev` to build `build/rattle-dev` from `build/rattle` or a verified seed in `RATTLE_COMPILER_CACHE` (the queue adds `--optimize`). Set `RATTLE_DEV_CACHE` on a trusted single-user host to share content-addressed per-crate dev outputs across worktrees, and `RATTLE_BAZEL_DISK_CACHE` to share Bazel proof outputs across worktrees. `scripts/rattle-proofs.sh` also accepts opt-in `RATTLE_BAZEL_REMOTE_CACHE` (with `RATTLE_BAZEL_REMOTE_UPLOAD=1` to enable uploads and `RATTLE_BAZEL_REMOTE_TIMEOUT` defaulting to `30s`) for a Bazel HTTP remote cache; because Bazel accepts cached proof and test verdicts from it, point `RATTLE_BAZEL_REMOTE_CACHE` only at a cache writable exclusively by trusted `main` jobs. Don't run `--dev` beside another bootstrap in the same checkout, since they share generated sources. See [the development bootstrap report](docs/bootstrap-spike.md) for its cache and trust boundaries.

On a trusted single-user host, set `RATTLE_COMPILER_CACHE` to an external directory to let `rattle-proofs` and `./bootstrap.sh --from-cache` reuse a verified `build/rattle` from another worktree (or reuse a `by-compiler` entry when only `rattle/library/` changed). The cache is strictly opt-in. `bootstrap.sh` publishes an entry only after stages 4 and 5 compare byte-for-byte, keyed by the AnTT, compiler (full and compiler-only), logic, and image inputs with a SHA-256 sidecar for corruption detection. Do not use a shared or untrusted writable cache, since this setting controls which local compiler binary is copied into the worktree.

## Testing

The tests run unverified programs, so we recommend running them in a sandbox. Together these take over two hours on 12 cores, and you should allow 32 GiB of memory and 100 GB of disk.

```sh
bazel test --define checked=off //...              # tests, and proofs of the logic and of every crate
bazel test //compiler:proved //compiler:verdicts   # the rest of the compiler's proofs, such as its verdicts
```

Each proof step removes its temporary AnTT cache by default. To [recheck a verdict](bootstrap/recheck/README.md),
build with `--//bazel:keep_proof_caches=true` from the start. After upgrading or switching back
to the default, run `bazel clean` once to reclaim old `*.cache` directories under `bazel-bin`.
A sandboxed step cannot see those old outputs to remove them.

Keep Bazel's default output root under `~/.cache/bazel` so host cleanup can manage it.
Avoid directing Bazel to a separate output root under `/tmp` for each checkout.

The `rattle` executable checks these proofs itself, and it is not verified since it links AnTT and musl. You can [recheck the backend's proofs](bootstrap/recheck/README.md) with AnTT alone.

## Layout

| Folder | Contents |
|---|---|
| `compiler/` | The compiler, as ordinary Rattle crates |
| `library/` | `core`, `alloc`, `std` and the allocators, with their proofs |
| `logic/` | The semantics of MIR and the program logic, as AnTT libraries |
| `bootstrap/`, `reference/` | The backend and front end, written in AnTT, that bootstrap the compiler |
| `examples/` | Larger verified programs, such as [a compiler](examples/exprc/README.md), [zlib](examples/zlib/README.md) and [a ray tracer](examples/ray_tracer/README.md) |
| `tests/` | Compiler tests and [smaller verified programs](tests/programs/README.md) |
| `docs/` | The guide, the threat model, and references for [macros](docs/MACROS.md) and handwritten proofs |
| `tools/` | [The formatter](tools/format/README.md), [a tracer](tools/tracer/README.md) and other utilities |
| `bazel/`, `antt/` | Bazel rules and links to AnTT's libraries |
| `third_party/` | Ported code, and the licenses of the projects that Rattle builds on |

Each crate keeps its specifications in `specs/` and its proofs in `proofs/`. See [RELATED_WORK.md](RELATED_WORK.md) and [NOTICE](NOTICE) for the work that Rattle builds on.
