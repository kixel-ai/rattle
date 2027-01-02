# Bootstrapping

The Rattle compiler is written in Rattle, so something else has to compile it first. We use AnTT for this, which means that you can build the whole toolchain from source without a prebuilt Rattle binary. See [building from source](../README.md#building-from-source) for the commands.

## Stages

`bootstrap.sh` runs a fixed schedule, similar to rustc's.

| Stage | Built by | Result |
|---|---|---|
| 0 | Cargo | AnTT |
| 1 | AnTT | A slow compiler without the prover |
| 2 | Stage 1 | The full compiler |
| 3 | Stage 2 | A dev build, which is fast enough to run O3 |
| 4 | Stage 3 | An O3 build |
| 5 | Stage 4 | Another O3 build, which must match stage 4 byte for byte |

For stage 1, AnTT runs a small Rattle compiler that is itself written in AnTT. [The reference front end](../reference/README.md) lowers source to MIR, and a simple backend in `backend/` turns that MIR into an executable. This backend is verified against [the same theorem](../compiler/backend/refinement/README.md) as the main compiler, and AnTT checks its proof directly. That theorem assumes that the reference's MIR never faults, which we don't prove.

## Migrating from an older compiler

`./bootstrap.sh COMPILER` has `COMPILER` build stage 1, so its front end has to know every intrinsic that `library/core` calls. A change that adds an intrinsic therefore takes two commits: one that teaches the front ends its name (`compiler/lower` and `../reference`), and a later one that calls it from `core`. A compiler from before both can build only the first. Without an argument, `bootstrap.sh` needs none of these steps, since AnTT and the reference front end of the same commit build stage 1.

| Compiler built from | Steps |
|---|---|
| The codec commit or later | `./bootstrap.sh COMPILER` |
| `b3c879a96` or later, but before the codec commit | Build the codec commit first, then use that compiler for the newer commit |
| Before `b3c879a96`, such as the initial release (`3237c1496`) | Build `b3c879a96` first, then the codec commit with that compiler, then the newer commit |

An older compiler stops in stage 1 at the crate `core`, with `error: this calls an intrinsic that doesn't exist, or has another signature`:

- `b3c879a96` is the first commit of [#6](https://github.com/kixel-ai/rattle/pull/6), which adds the intrinsics for bit moves, carryless products, SHA-256 and prefetch. Without it, the error is in `library/core/src/num/unsigned/carryless.rt`.
- The codec commit is [#203](https://github.com/kixel-ai/rattle/pull/203), which teaches the front ends the intrinsics for the codec steps of vectors and for masked accesses, from `simd_avg_round` to `simd_masked_store`. `core` doesn't call them until [#35](https://github.com/kixel-ai/rattle/pull/35). Without it, the error is in `library/core/src/simd/codecs.rt`.

From `b3c879a96` or later, run this from `rattle/`, with an absolute path for `OLD`. The first line finds the codec commit on `main` by what it added:

```sh
codecs=$(git log --first-parent --format=%H -S'"simd_avg_round"' origin/main -- compiler/lower/src/emitter/vectors.rt | tail -n 1)
git worktree add --detach ../../rattle-codecs "$codecs" &&
../../rattle-codecs/rattle/bootstrap.sh OLD &&
./bootstrap.sh ../../rattle-codecs/rattle/build/rattle &&
git worktree remove --force ../../rattle-codecs
```

From before `b3c879a96`, build that commit first, and use its compiler as `OLD` above:

```sh
git worktree add --detach ../../rattle-b3c879a96 b3c879a96 &&
../../rattle-b3c879a96/rattle/bootstrap.sh OLD
```

Each run checks that its own stages 4 and 5 are equal. Stage 5 depends only on the source, so the result is also the same file, byte for byte, as `./bootstrap.sh` without an argument makes from that commit.

To reuse an already-verified `RATTLE_COMPILER_CACHE` entry without rebuilding, run `./bootstrap.sh --from-cache` (seedless; fails closed on cache miss or stamp mismatch). `--from-cache` runs no bootstrap stage and never verifies a seed migration or stage 4/5 equivalence; `./bootstrap.sh` and `./bootstrap.sh <seed>` always run stages 1–5.

The `_relaxed` forms of the atomic intrinsics, such as `atomic_load_relaxed` and `fetch_add_relaxed`, are at the first of their two commits. The compiler knows all eight and the reference front end, which builds stage 1 without a seed, only those for a load, a store, a swap, `compare_exchange` and `fetch_add`. `core` doesn't call any yet, so the table has no row for them. This finds the commit that taught them to the front ends:

```sh
git log --first-parent --format=%H -S'"_relaxed"' -- compiler/lower/src/emitter/calls.rt | tail -n 1
```

A change that adds another such step has to add its row here, once it has been run.

The conditions `cfg(target_pointer_width = "32")` and `cfg(target_pointer_width = "64")` in a `.rt` file are at the first of their two commits. Both front ends know them, but `core` has none yet, so the table has no row for them, and an older compiler would stop at the first with `error: outside a .rs file, the only condition is cfg(test)`. This finds the commit that taught them to the front ends:

```sh
git log --first-parent --format=%H -S'is_target_condition' -- compiler/syntax/expand/src/conditions.rt | tail -n 1
```

The `--unproved` change needs no intermediate compiler of its own. In a checkout of the codec commit, from `rattle/` on x86-64 Linux, use a copy of the pre-change compiler (for example, from `427302320`) as the seed.

```sh
seed=$(mktemp)
install -m 700 /path/to/old/rattle "$seed"
quest gate ./bootstrap.sh "$seed"
cmp build/stage4/rattle build/stage5/rattle
rm "$seed"
```

Before each batch, `compile` in [steps.sh](steps.sh) probes that compiler's `object --help`. The old seed rejects `--unproved` on `object`, so it builds stage 1 without the flag on that step. The resulting stage 1 compiler requires the flag when it builds stage 2. Every later compiler uses it for `mir` and `object`; `bodies` remains a proof input and accepts the legacy invocation without the flag. The same probe selects `mir` or `mir --unproved` in `export-compiler-mir.sh`. An unknown usage message stops the build. Rebuild old artifacts before mixing steps across this change.

The intrinsics for AES, SHA-512 and wiping memory, from `simd_aes_enc_round` to `simd_sha512_schedule` and `zeroize_bytes`, are at the first of their two commits. The front ends know them, but `core` doesn't call them yet, so the table has no row for them, and `b3c879a96` or later still builds this source. The commit that calls them from `core` adds the row, and its intermediate compiler is built from the commit that taught them to the front ends. From a checkout of `main`, this finds that commit:

```sh
git log --first-parent --format=%H -S'"simd_aes_enc_round"' -- compiler/lower/src/emitter/vectors.rt | tail -n 1
```

## Remaking AnTT's profile

AnTT is most of the time of a proof, and that time is spread over thousands of functions, none of which takes 5%. So `image/antt.profdata.gz` tells LLVM which of them run often, and it lays out and inlines the image's code by that. The profile changes neither what AnTT checks nor its integer overflow checks.

LLVM ignores the counts of a function that has changed since, and those of every function if the toolchain, the image's Cargo profile or the path of a crate changes. That costs speed, and nothing else.

**Policy:** Do **not** regenerate or commit `image/antt.profdata.gz` in ordinary feature or performance PRs. Updating the 1.6 MB binary blob bloats git history, forces a full 5-stage bootstrap on the PR, and goes stale as soon as concurrent AnTT PRs merge. Remake it only in a dedicated profile-refresh PR after major toolchain, Cargo-profile, crate-path, or hot-path changes (about 20 minutes):

```sh
(cd ../antt && rustup component add llvm-tools)
bootstrap/image/train.sh
```

That builds `antt` with counters and has it check AnTT's own libraries. Two runs count slightly differently, so the file is checked in, and then every checkout builds the same compiler. The profile is for the image alone: `build-static.sh` and Bazel build without it, and `../antt/tools/pgo/build.sh` makes one for a standalone `antt`.

## Rechecking proofs

The `rattle` executable normally checks proofs itself, so a buggy compiler could accept a bad proof. For a program without `async`, assembly, or foreign code, you can instead [recheck its proofs](recheck/README.md) with AnTT alone and then compile it with the bootstrap backend.

## Building with another backend

Our backend only makes x86-64 code. Another one, such as rattle2's `mir2llvm` for AArch64 Linux, can compile the compiler from two parts. Nothing here is proved, and no theorem covers the result.

**1. The MIR.** This runs a compiler that can build this source, by default `$RATTLE_BIN` or else `build/rattle`, and takes about a minute. An `antt` built from `../antt` has to be on the path, or in `build/cargo/release`.

```sh
bootstrap/export-compiler-mir.sh OUTPUT [RATTLE]
```

For a proved program, use the [whole-program MIR export](../docs/REFERENCE.md#exporting-mir) instead. `rattle verdict --mir` emits `proved-mir`, including any verified assembly routines. With foreign selectors such as `--axiom antt`, omit `--image` and consume `conditional-mir` with a backend that handles the embedded foreign crossings and axioms. Check the source hash and attestation before using either file. `verified compile` refuses foreign imports and machine code.

It compiles the same crates as stage 2, in the same order and with the same options, but with the step `mir` in place of `object`. The order comes from the checked-in `bootstrap/crates.sh` manifest, which `bootstrap/check-crate-graph.sh` validates against Bazel. Generated sources and caches stay in a private temporary workspace, so parallel runs do not clobber `build/`. `OUTPUT` mustn't exist, and appears only once all of it is written:

| File | Contents |
|---|---|
| `crates` | A line for each crate, after those of its dependencies: its name, its root module, and the names of its direct dependencies. The first is `core`, and the last is `rattle`, which has `main`. |
| `NAME.mir` | The output of `rattle mir --unproved` with a [header](../compiler/cli/src/header.rt) of kind `mir`, crate and dependency versions, compilation limits and a `(Unit, Foreign)`. The `Unit` holds the crate's functions and declarations. [Foreign](../compiler/backend/bodies/src/foreign.rt) lists the link symbol and adapter name for each foreign function. |
| `NAME.interface`, `NAME.codegen-interface` | What a crate above this one is compiled against, as `--interface` and `--codegen-interface`. |
| `antt.shims` | The output of `rattle shims` for `antt`, the one crate with an `extern "Rust"` block. It is Rust, with an `extern "C"` function for each import, whose symbol is the one in `antt.mir`'s `Foreign`. |
| `SHA256SUMS` | The hashes of all the others. |

The files name no path outside this repository, so the same source and compiler give the same bytes in any checkout.

**2. The foreign code.** This compiles AnTT, [its facade](../compiler/antt-facade) and those shims to a static library. Stable Rust is enough, and it needs no Rattle compiler.

```sh
bootstrap/build-static.sh OUTPUT/antt.shims libantt.a
```

`TARGET` picks another of Rust's targets than the machine's own, such as `aarch64-unknown-linux-musl` or `aarch64-apple-darwin`. The latter is a native Apple-silicon build and uses stable Rust. To link the library:

- Give `main` yourself. The library has none, and `rattle.imports` is only for our own linker.
- Add the system libraries that the build prints. On Linux the fixture uses `-lpthread -lm -ldl` and `-Wl,--build-id=sha1`. On macOS use `-lpthread -lm` and omit both `-ldl` and GNU's `--build-id` flag. Apple `ld` writes an `LC_UUID` load command into each linked image. AnTT reads the executable's UUID from memory. When linked as `libantt_facade.dylib`, it appends the loaded library's UUID, so replacing either image invalidates the cache. A missing UUID disables reuse.

On Linux it has [the image's allocator](image/allocator.rs). Darwin uses Rust's system allocator because Apple's pthread mutex initialization can allocate while that image allocator is initializing. It has none of [the image's memory functions](image/memory.rs), which are for x86-64, so libc's are used instead. `bootstrap/check-static.sh` builds the library from a few shims, then links and runs a C program that calls them. To run the facade's own tests, which also need a build id:

```sh
workspace=$(WORKSPACE_ONLY=1 bootstrap/build-static.sh OUTPUT/antt.shims libantt.a)
(cd "$workspace" && cargo test --release --package antt-facade)
rm -rf "$workspace"
```

On Linux, add `RUSTFLAGS=-Clink-arg=-Wl,--build-id=sha1` to that test command when its test binary needs a fixed GNU build id. On macOS no linker flag is needed. `bootstrap/check-static.sh` links the C fixture, checks its `LC_UUID` with `otool` and `dwarfdump`, prints the non-empty `src-…bid-…` identity read by AnTT, and runs the same executable twice. It requires an `.oantt` artifact after the first run and confirms that its timestamp is unchanged on the second run, which verifies cache reuse.

## What is trusted

- AnTT and the Rust toolchain that builds it.
- The reference front end, which is not verified.
- The semantics of MIR and the model of x86 and Linux.
- The shell scripts that drive the build.

The final `rattle` executable is not verified, since it statically links AnTT (written in Rust) and `bootstrap.sh` builds it without checking proofs. [BACKEND.md](BACKEND.md) has the precise theorem, the full trusted base and the backend's design.
