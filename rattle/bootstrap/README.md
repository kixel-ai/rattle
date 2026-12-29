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
| `fc77eed97` or later with pointer-width conditions | `./bootstrap.sh COMPILER` |
| `b3c879a96` or later without pointer-width conditions | Build the bridge below, then use it for the current tree |
| Before `b3c879a96`, such as the initial release (`3237c1496`) | Build `b3c879a96` first, then build the bridge and the current tree |

Run the steps you need from `rattle/` on x86_64 Linux. Set `SEED` to the absolute path of your existing compiler. Each bootstrap checks that its stages 4 and 5 are byte identical.

**Intrinsics.** [#6](https://github.com/kixel-ai/rattle/pull/6) added bit moves, carryless products, SHA-256 and prefetch. A compiler from before `b3c879a96` stops in stage 1 at `library/core/src/num/unsigned/carryless.rt` with `error: this calls an intrinsic that doesn't exist, or has another signature`. Build the first commit of that PR to get a compiler that knows these intrinsics.

```sh
git worktree add --detach ../../rattle-b3c879a96 b3c879a96
../../rattle-b3c879a96/rattle/bootstrap.sh "$SEED"
SEED=$(realpath ../../rattle-b3c879a96/rattle/build/rattle)
```

**Pointer width.** [#22](https://github.com/kixel-ai/rattle/pull/22) introduced `#[cfg(target_pointer_width = "64")]` and its 32-bit counterpart in `core`. Older compilers allow only `cfg(test)` in `.rt` files and stop in stage 1. Build the new front end with the three affected modules restored from the parent of `fc77eed97`. The resulting bridge compiler understands the conditions and can build the current tree.

```sh
bridge=$(realpath -m ../../rattle-fc77-bridge)
git worktree add --detach "$bridge" fc77eed97
git -C "$bridge" restore --source=fc77eed97^ -- \
  rattle/library/core/src/num/bits.rt \
  rattle/library/core/src/num/bytes.rt \
  rattle/library/core/src/num/endian.rt
"$bridge/rattle/bootstrap.sh" "$SEED"
./bootstrap.sh "$bridge/rattle/build/rattle"
git -C "$bridge" restore -- rattle/library/core/src/num
git worktree remove "$bridge"
```

If you also built the intrinsics commit, remove its checkout with `git worktree remove ../../rattle-b3c879a96`. Bootstrapping without a seed skips both migrations.

A change that adds another such step has to add its row here, once it has been run.

## Remaking AnTT's profile

AnTT is most of the time of a proof, and that time is spread over thousands of functions, none of which takes 5%. So `image/antt.profdata.gz` tells LLVM which of them run often, and it lays out and inlines the image's code by that. The profile changes neither what AnTT checks nor its integer overflow checks.

LLVM ignores the counts of a function that has changed since, and those of every function if the toolchain, the image's Cargo profile or the path of a crate changes. That costs speed, and nothing else. After such a change, remake the profile, which takes about 20 minutes:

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

It compiles the same crates as stage 2, in the same order and with the same options, but with the step `mir` in place of `object`. The order comes from the `deps` in each `BUILD.bazel`. It writes some generated sources under `build/`, so don't run it beside `bootstrap.sh`. `OUTPUT` mustn't exist, and appears only once all of it is written:

| File | Contents |
|---|---|
| `crates` | A line for each crate, after those of its dependencies: its name, its root module, and the names of its direct dependencies. The first is `core`, and the last is `rattle`, which has `main`. |
| `NAME.mir` | The output of `rattle mir`: [a header](../compiler/cli/src/header.rt) that names the version of `RATTLE`, then a `(Unit, Foreign)`. The `Unit` is the crate's own functions and declarations. [`Foreign`](../compiler/backend/bodies/src/foreign.rt) is only names, with two for each of the crate's own foreign functions: the symbol that it is linked by, and that of its adapter in our backend. |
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
- Add the system libraries that the build prints. On Linux the fixture uses `-lpthread -lm -ldl` and `-Wl,--build-id=sha1`. On macOS use `-lpthread -lm` and omit both `-ldl` and GNU's `--build-id` flag. Apple `ld` writes an `LC_UUID` load command into every linked executable, and AnTT uses that UUID as its cache build id.

On Linux it has [the image's allocator](image/allocator.rs). Darwin uses Rust's system allocator because Apple's pthread mutex initialization can allocate while that image allocator is initializing. It has none of [the image's memory functions](image/memory.rs), which are for x86-64, so libc's are used instead. `bootstrap/check-static.sh` builds the library from a few shims, then links and runs a C program that calls them. To run the facade's own tests, which also need a build id:

```sh
WORKSPACE_ONLY=1 bootstrap/build-static.sh OUTPUT/antt.shims libantt.a
(cd build/cargo/static && cargo test --release --package antt-facade)
```

On Linux, add `RUSTFLAGS=-Clink-arg=-Wl,--build-id=sha1` to that test command when its test binary needs a fixed GNU build id. On macOS no linker flag is needed. `bootstrap/check-static.sh` links the C fixture, checks its `LC_UUID` with `otool` and `dwarfdump`, prints the non-empty `src-…bid-…` identity read by AnTT, and runs the same executable twice. It requires an `.oantt` artifact after the first run and confirms that its timestamp is unchanged on the second run, which verifies cache reuse.

## What is trusted

- AnTT and the Rust toolchain that builds it.
- The reference front end, which is not verified.
- The semantics of MIR and the model of x86 and Linux.
- The shell scripts that drive the build.

The final `rattle` executable is not verified, since it statically links AnTT (written in Rust) and `bootstrap.sh` builds it without checking proofs. [BACKEND.md](BACKEND.md) has the precise theorem, the full trusted base and the backend's design.
