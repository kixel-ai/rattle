# Rattle reference

In Rattle each value has one owner, who can lend it to many readers with `&`, or to one writer with `&mut`. It has structs, enums, pattern matching, generics, traits, closures and `async`.

**Where the types can't show that code is safe, Rattle asks for a proof.** The same proofs can show that it is correct.

Most examples here are from our tests.

## A crate

| Path | What it holds |
|---|---|
| `src/` | The code and its contracts, in `.rt` files. Code with no contracts may be in `.rs` files. |
| `specs/` | The definitions that contracts use, in AnTT |
| `proofs/` | The proofs, in AnTT |
| `lemmas/` | Proofs that other crates may import. They are the modules below `specs/Lemmas.antt`, which lists them. With `pub mod Lemmas` in `specs/Lib.antt`, they are `Rattle.CRATE.specs.Lemmas.NAME`. |
| `BUILD.bazel` | A `rattle_library` or `rattle_binary` rule |

```
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "program",
    deps = ["@rattle//library/std"],
)
```

The rule's name is the crate's, so it has to be an identifier, and not a keyword. The crate's root is `src/main.rt` or `src/lib.rt`. By default, every rule in a Bazel package takes that package's `src/`, `specs/` and `proofs/`, so give a library with proofs and its binary a folder each.

A crate may be in a Bazel module of your own, as [this one](../tests/outside) is. Copy `.bazelversion` there, and write our labels as `@rattle//library/std`, and our flags as `--@rattle//bazel:max_type_depth`. A crate is visible to every package unless its rule says otherwise, but a `rattle_logic` needs a `visibility` for that. Each module checks the logic and the library's proofs again.

A crate's name is its target's, up to the first dot. So a second rule for the same proved source, such as one with `o3 = True`, needs a name like `NAME.o3`. With `whole_program = True` as well, O3 optimizes all of a program's crates as one, which can make it faster.

In `specs/`, `proofs/` and `lemmas/`, a folder `NAME` needs a file `NAME.antt` beside it, with a `pub mod` line for each of its files. `proofs/Invariants.antt` takes no such line. A clause writes `specs.name` for what `specs/Lib.antt` exports, and needs [an import](#imports) for anything else. A file of `specs/` imports its crate's types from `Rattle.CRATE.types`, as in `from Rattle.tree.types use Tree`.

To learn what a crate promises, read its contracts and `specs/`, and whatever they import from `lemmas/`. You needn't read `proofs/`, since AnTT checks them.

To import another AnTT library there, list it in a `rattle_logic`, and give that as the `logic` of the crate and of each one above it, as [here](../tests/prover/libraries/order/BUILD.bazel). One above may list more libraries, but has to keep these in the same order. Read whatever the contracts cite of it, as you would `specs/`. AnTT's warnings, such as for a misspelled pattern, aren't errors there, so run `antt check` on it.

Such a library can't share a name with one that our logic uses, which [`bazel/BUILD.bazel`](../bazel/BUILD.bazel) lists. One of those is `collections`, AnTT's `port/collections`. [The recheck's scripts](../bootstrap/recheck/README.md) don't mount it, so they fail on a claim or a spec that imports it directly. The name `mathlib` is free. `kixel-ai/rattle` removed the full Mathlib translation, `antt/mathlib`, which is [still at commit 3237c1496](https://github.com/kixel-ai/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/mathlib); these rules never had a target for it.

A build proves a crate afresh after any edit. While you work on a large one, `bazel run //PACKAGE:NAME.dev` rechecks only what changed. It gives no verdict. Add `-- --only PREFIX` to check just some functions, and run `NAME.tests.dev` for its tests.

A crate's root may list the targets that it supports, as in `#![targets("x86_64-linux")]`, and each of its dependencies has to support those too. That is the only `#![targets(...)]` name Rattle's built-in verified x86-64 Linux backend accepts so far (multi-OS target names are tracked in `kixel-ai/rattle#241`). Portable crates proved as 64-bit MIR are compiled across 64-bit Linux, Apple, Android, Windows, Rust, and `wasm32` by [`kixel-ai/snek`](https://github.com/kixel-ai/snek) (`mir2llvm`/`mir2rs`); 32-bit targets like `wasm32` are not covered by a 64-bit verdict and rely on runtime overflow checks. Without the line a crate still builds for x86-64 Linux, but its goals have to hold for a 32-bit `usize` too.

A constant or a static that calls the library, such as `AtomicUsize::new(0)` or `size_of`, needs `const_eval = True` in its crate's rule. So does a `thread_local!`.

A program starts at `main`, which may also return its exit status as a `u8`. The build fails unless the proofs check. A rule with `proved = False` skips them, and those of the crates below it. Then nothing is guaranteed, even of safe code, and a proved crate can't depend on it.

A proved build that passes usually prints nothing. Its verdict prints any axioms, and notes on unusual options, such as changed limits or a small stack. `NAME.verdict` is the verified executable, and `bazel-bin/PACKAGE/NAME` is a copy of it. Both are the last successful build's, and can stay there after a build that fails. So go by Bazel's exit status, and not by whether they exist.

`rattle build --unproved` skips them too, and needs no Bazel. With `--incremental` it keeps running, and builds again each time you press Enter, redoing only what your edits reach. With `--watch` it builds again whenever a file changes. It patches the executable, so the program behaves like a fresh build's but has other bytes. Unlike a fresh build, it needs a definition of each `extern "Rattle"` function, such as the allocator's, even if only unreached code calls it. Leaving out unused crates can avoid that. A session also doesn't recheck an impl for `str` or `[T]` when just its trait changes, so restart it then.

[`#[test]` functions](../tests/runner/README.md) are proved like any other, by every build of a proved crate, unless its rule lists their module in `unproved_tests`. Crates that only tests use go in `test_deps`. To call a function with `io` clauses, [a test writes `always io { ⊤ }`](../tests/runner/README.md#tests-that-do-io).

### A rule's attributes

These are the common ones. [`rules.bzl`](../bazel/rules.bzl) and [`proofs.bzl`](../bazel/proofs.bzl) have the rest.

| Attribute | Meaning |
|---|---|
| `deps`, `test_deps` | The crates that it names, and those that only its tests name |
| `o3` | Makes a release build. The default is a dev build. |
| `whole_program` | With `o3`, optimizes all the crates as one |
| `profile` | With `o3`, a file of what ran when it was last measured, which guides the optimizer |
| `fuel` | A dev build's budget for optimizing |
| `stack_size` | The stack size in bytes, when `ulimit -s` is too large. [A library that foreign code calls](../compiler/backend/abi/ffi/README.md#a-library) ignores `ulimit -s`. |
| `processor` | Which processor's `asm fn`s run their code. A verdict with such code holds only there. |
| `const_eval` | Its constants run another crate's `const fn`, or need the layout of another crate's type |
| `crate_edition`, `crate_features`, `crate_env`, `debug_assertions` | The edition, `cfg` features, `env!` values and debug assertions of its `.rs` files |
| `proved` | `False` skips its proofs |
| `unproved` | Modules that its theorem leaves out, except for what the crate's other modules use, which still needs a proof. A program that needs the rest at run time gets no verdict. A constant that is computed while compiling may call into such a module, since proofs see only its value. |
| `unproved_tests` | Test-only modules excluded from proving |
| `axioms` | [The axioms](#axioms) (AnTT or foreign-function axioms such as `"crate::fn"`, `"crate::mod::*"`) that its specs and proofs may use |
| `logic` | A `rattle_logic`, if its specs or proofs import other AnTT libraries |
| `sliced` | Each verdict takes only the items that the program reaches, which is faster for a large library |
| `baseline` | Forces one-pass baseline codegen (`--baseline`) |
| `fallback` | Set `False` (`--no-fallback`) to fail instead of retrying with fewer optimizations |
| `needs_type_depth` | Proves the crate from this type depth up so raising `--//bazel:max_type_depth` does not re-prove it |
| `table_space`, `foreign_stack` | Runtime generic-table virtual address space (default 256 MiB) and foreign-call stack budget (default 100 KiB) |
| `cc_deps`, `rust_deps` | Foreign C/C++ and Rust library dependencies (links hosted image and produces a conditional verdict) |
| `large`, `proof_megabytes` | Its steps of proving reserve more memory |
| `threads` | Threads for each step. Raise it for a large crate. |

### Build flags, CLI commands, and tools

- **Implicit targets & Bazel flags:** `--output_groups=code` compiles a `rattle_library` without proving. `NAME.dev` and `NAME.tests.dev` cache incremental trial state in `RATTLE_DEV_STATE` and forward extra flags such as `-- --only PREFIX --no-callees`. `--define checked=take` replays pre-checked logic/stdlib proof archives from `build/checked/` (`--define checked=record` generates them); `--//bazel:rattle=//target` swaps the compiler binary. By default that is `build/rattle`, and a build fails if its `rattle version` differs from this checkout's compiler, AnTT or logic; `--//bazel:allow_stale_rattle=true` takes it anyway, for a bisection or after an edit to `library/` alone. [`bazel/limits.bzl`](../bazel/limits.bzl) exposes 17 `--//bazel:*` limit flags, [`bazel/choice.bzl`](../bazel/choice.bzl) defines swappable variant flags (`select` + `alias`), [`bazel/safety.bzl`](../bazel/safety.bzl) defines `provable_library` / `provable_binary` (auto-applying a `ghost.patch`), and `rattle_exports` / `rattle_join` embed Rattle libraries into C/Rust images ([FFI README](../compiler/backend/abi/ffi/README.md)).
- **`rattle` CLI subcommands:** `rattle version` prints the hashes of the source that the compiler was built from: its own, AnTT's and that of the logic. Beyond `build` (`--unproved`, `--incremental`, `--watch` with in-place ELF patching) and `expand`, `rattle` exposes 18 steps including `verdict --mir` (emit an authenticated `proved-mir` or `conditional-mir` file for external backends), `theorem --trial --only PREFIX --no-callees --records FILE`, `--notes` (print functions declined/unsimplified by O3), `--no-fallback`, `interpret MIR... --seed N` (add `--unreliable` to simulate IO and system call failures deterministically), and `shims` (type-checked Rust FFI glue). Independent verification uses `//compiler/cli/verified`, `//compiler/cli/listing`, `Guarantee.antt` (`refl` claim checks), and [`bootstrap/recheck/recheck.sh`](../bootstrap/recheck/README.md) (`KERNEL=both` runs AnTT's proved kernel).

- `bazel build --//bazel:notes` passes `--notes` to `object`, `build` and `verdict`. The optimizer writes diagnostics to stderr, including for library crates.
- **Tools in `rattle/tools/`:** [`stack-depth`](../tools/stack-depth/README.md) (`stack_test` verifies baseline call-graph stack bounds against `recursion.txt`), [`tracer`](../tools/tracer/README.md) (binary-patching multi-threaded critical-path profiler + proved `#[total]` `//tools/tracer/trace` marks), [`frames`](../tools/frames/README.md) (O3 inlined-frame DWARF injector for `perf`), [`profile`](../tools/profile/README.md) (PGO profile collector for `--profile`), [`format`](../tools/format/README.md) (formally verified `.rt` formatter supporting `#[rattlefmt::skip]`), and [`float-constants`](../tools/float-constants/README.md) (384-bit minimax polynomial fitter).
- **AnTT CLI & tools:** `antt report DIR` (JSON step/memory/tactic profiler; see [`antt/docs/slow-checks.md`](../../antt/docs/slow-checks.md)), `antt info FILE` (verified blank-filling edits), `antt info FILE:L1:C1-L2:C2` (subexpression type), `antt tokens`, `antt lsp`, `antt nf --shared`, `antt check --no-advice`, `antt-export`, and [`antt/tools/`](../../antt/tools) (`tidy`, `pgo`, `recursion-audit`, `limit-ladder`, `paste-back`, and `tools/cfg/{recheck,audit-comparisons,audit-read-back}.toml`).

### Exporting MIR

`rattle verdict --mir` writes a whole program for another backend. Supply the same theorem files, logic and options as for an executable verdict. For foreign calls, replace the image with `--mir` and keep the `--axiom` selectors. For example, a program that imports `app::read` can use the following command with its usual logic arguments.

```sh
rattle verdict --crate-name app --output app.mir --mir --axiom app::read "${logic[@]}" app.theorem
```

Each import must match a selector such as `app::read`, `app::io::*` or `app`. A conditional verdict covers the MIR under those contracts. The backend is responsible for supplying the imports and respecting their ABI. The file includes the exact text of the adjacent `.axioms` list, so the assumptions travel with the program even if the list is lost. A logic axiom alone does not make a foreign import.

The [file header](../compiler/cli/header/src/lib.rt) starts with `rattle SOURCE_HASH KIND` and a newline. The length-prefixed versions block is empty of dependencies for a whole program. The checksummed [MirFile](../compiler/cli/src/mir_file.rt) follows. It holds the limits, main item ID, crates, optimization hints and an encoded attestation. The attestation repeats the kind and records the target (`x86_64-linux`), ABI (`sysv`), non-default source options by crate, axioms, imports with their symbols and encoded crossings, and assembly routines with machine code, processor requirement and reference bodies. Each crate's options are NUL-prefixed `--feature NAME`, `--env NAME=VALUE`, `--edition YEAR` or `--no-debug-assertions` strings from its theorem. Avoid putting secrets in `--env`.

| Kind | Producer | Handling by `verified compile` |
|---|---|---|
| `proved-mir` | `rattle verdict --mir` | Accepted by default for programs without machine-code routines |
| `conditional-mir` | `rattle verdict --mir --axiom PATH` | Refused, even with `--unproved` |
| `unproved-mir` | `verified mir --unproved` or a cut by `listing` | Requires `--unproved` |

Consumers must check the compiler version, kind, checksum and attestation. These identify the producer's format and catch accidental substitutions. A writer can forge a file, so trust the writer or [recheck the proof](../bootstrap/recheck/README.md).

For a single crate, `rattle mir --unproved` produces a `mir` file for `rattle interpret`. Supply one `--codegen-interface` per `--interface` for layout and frame checks. The interpreter checks the crate and dependency versions across all inputs. The `object` step also requires `--unproved`. `bodies` accepts the legacy invocation without the flag because its output is verified later by `rattle verdict`.

## Starting with no proofs

In a module with `#![dialect(Rust)]`, overflow and bad indices panic, a float may be a NaN, and every type that it declares can be dropped. So [this](../tests/first_programs/word_frequency/src/main.rt) is proved safe with no contract and no `proofs/`:

```rattle
fn normalize(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphabetic())
        .collect::<String>()
        .to_lowercase()
}
```

That proof says only that the program is safe. It may still panic, run forever or print anything.

A `.rs` file is in that dialect with no attribute, and you can't write a contract in it. Its comparisons and collections have no laws, unless it imports those of `std::lang::rust::native`. Then a handwritten `Eq` or `Ord` [states its function in `specs/`](../tests/dialect/earliest/specs/Impls.antt) and [proves its laws in `proofs/`](../tests/dialect/earliest/proofs/Impls.antt). If that needs a contract on a helper or a closure, rename the file to `.rt` and add the attribute. To add a first contract to a large `.rs` file, you can instead move just that type or function into a small `.rt` file, and the rest is then verified against it. The two dialects can call each other, and [the dialect's README](../tests/dialect/README.md) has its rules. The rest of this guide is about plain Rattle.

## Contracts

The syntax in this section is still changing.

```rattle
#[total]
pub fn max(x: u8, y: u8) -> u8
    ensures { result ≡ specs.larger x y }
{
    if x < y { y } else { x }
}
```

The text in a clause's braces is AnTT, and is never run. It sees mathematical values, so a `u8` is a natural number and a `Vec` is a list. `≡` is equality, `×` is "and", `⊎` is "or" and `→` is "implies". To write just `larger`, add `ghost { from Rattle.CRATE.specs use larger };` to the file. Unlike an AnTT file, a clause can't skip [the import](#imports) by writing a whole path like `std.List.map`.

AnTT reserves some words, so a clause writes a parameter with such a name between marks, as `«data»`. They are `data`, `record`, `module`, `package`, `open`, `elim`, `axiom`, `abbrev`, `unfold`, `unfolding`, `unfoldable`, `ruleset`, `mutual`, `infix`, `infixl`, `infixr`, `Type`, `coe`, `fcoe`, `tcoe`, `com` and `hcom`. No parameter of a proved function can be called `deriving`. A function with a reserved name needs the marks in `proofs/`, as in `abbrev pub «open» {𝓁} : open-given {𝓁, _}`.

A signed integer is a `ℤ`, which has its own operators, as in `x <ℤ pos 100` and `x +ℤ pos 1`. Write -5 as `pos 0 -ℤ pos 5`. This `ℤ` is `RattleIntegers.Integer`'s, and not `std.Int`'s.

[`specs/Lib.antt`](../tests/programs/separate/a/specs/Lib.antt) defines `larger`. It is an `abbrev` so that proofs can compute with it.

```antt
from Prim.Native.Nat use ℕ
from native.Bool use ltb
from std.Bool use cond

abbrev pub larger : ℕ → ℕ → ℕ
larger x y = cond (ltb x y) y x
```

AnTT's `docs/primer.md` teaches that language. In this module, `bazel build @antt_src//:antt` builds the `antt` command. A clause gets [the prelude's names](../logic/generated/src/Prelude.antt), such as `⊤`, but a file of `specs/` imports what it uses, such as `length` from `native.List`.

| Written | Means |
|---|---|
| Nothing | The function has no undefined behavior and does no IO of its own. It may panic, or never return. |
| `requires { P }` | Each function that calls it proves `P`. |
| `ensures { Q }` | `Q` holds if the function returns. |
| `#[never_panics]` | It doesn't panic. |
| `#[total]` | It doesn't panic, and it ends. A system call may block, so total code does no IO, except through a foreign function whose axiom says that it returns. |
| `#[unconfined]` | It may exit and do any IO, such as `println!`. Such a `main` can promise nothing, but may have a `limited_to`. |

Such a function may still do IO through what it is passed or finds in a static, such as a function pointer or a value that it drops. The code that makes that pointer or value needs the permission instead.

The first row also has an exception. If a crate's root is a `.rs` file, or has `#![dialect(Rust)]` and its `main` has no clause or is written by a macro, any function there with no clause about IO is unconfined, even in a plain Rattle module. We call that an unconfined crate.

That holds for a library too, so confined code can't call those functions. To avoid that, give the library a plain root, with `mod all; pub use all::*;`, and put `#![dialect(Rust)]` in that module.

`#![total]` and `#![never_panics]` set a crate's default. A function's `total_if` or `panics_only_if` replaces that, and `#[partial]` cancels `#![total]`, even on `main`, or on a type for its derives. `#![total(derives)]` leaves out each function whose body you or a macro write, and still covers the standard derives, constants and the closures in statics. On a generic function, each mark assumes the same of its bounds' methods. That includes methods that it never calls. If it calls none, write `total_if { ⊤ }` and `panics_only_if { ⊥ }` in place of the mark, so that its callers needn't show anything of them. Most functions can [say the same in a `spec`](../compiler/proving/statements/README.md#naming-the-other-clauses).

A closure keeps its crate's mark even if its function has a `panics_only_if`. To let it panic, give it its own, as in `|it| panics_only_if { ⊤ } { check(it) }`. If its `spec` promises less than its crate's mark, write `#[partial]` before its bars.

Ending assumes that no thread is starved. For an `async fn` it means that each poll returns, and not that the future finishes. No contract rules out running out of stack. A [limit](../compiler/proving/statements/README.md#what-a-call-may-do) can rule out the heap's abort, for code that uses the `try_` methods, as in [this program](../tests/programs/allowing/frugal).

A clause of several lines has to start below its `{`.

What the compiler computes, such as a constant or an array's length, is run and not proved. So its calls prove no `requires` and assume no `ensures`. A fault in that run is an error, and proofs see only the final value, which has to meet its type's invariants. To have such a call checked, make it in a `const fn`. A constant that holds a tuple or another crate's type, such as `(1 + 1, 2)`, has its operators' goals instead, unless its rule has `const_eval = True`.

A clause sees what a `&` points to as `x.now`. For a `&mut`, `x.old` is the value at the call and `x.new` is its value when the borrow ends. For a `&mut [T]`, the two are equally long.

```rattle
pub fn push(&mut self, value: T)
    ensures { self.new ≡ self.old ++ [ value ] }
```

Contracts can also describe [IO](../tests/programs/cat/src/main.rt), [locks](../tests/programs/counter/src/main.rt) and [cancellation](../tests/programs/cancel/src/main.rt). For a first proof about IO, start from [`cat`'s](../tests/programs/cat/proofs), and std's lemmas on [IO](../library/std/specs/Lemmas/Io.antt) and [claims](../library/std/specs/Lemmas/Claims.antt). [`std::algebra`](../library/core/src/algebra.rt) has ghost state in the algebras that proofs most often need, such as the shares of [a counter](../tests/programs/keyed/tally) or [a value that is chosen once](../tests/programs/keyed/consensus). It can also be in one that you define, as [this program](../tests/programs/keyed/in_order) does to prove what a channel delivers. [`core`'s README](../library/core/README.md#reading-a-contract) has the notation for these, and [the contract reference](../compiler/proving/statements/README.md) has the other clauses.

### Imports

An AnTT file starts with its imports. `from` brings items, and `use` brings a module. An operator's name has a `◌` for each operand.

```antt
from RattleGenerated.Prelude use List, length, ℕ, ◌>◌, ◌≡◌
from Rattle.CRATE.specs.Sizes use IsSmall, limit as bound
use Rattle.core.specs.Text.Utf8 as utf8
```

A `.rt` file puts each one in a block of its own, as in `ghost { from std.List use map };`. [The contract reference](../compiler/proving/statements/README.md#imports) has the rules, and [this file](../tests/prover/imports/src/lib.rt) has examples.

- **`RattleGenerated.Prelude` has the names that a clause gets.** Its `ℕ` is `Prim.Native.Nat`'s and its `length` is `native.List`'s. The `ℕ` of `std.Nat` and the `length` of `std.List`, which AnTT's primer uses, don't fit a clause.
- **A path is whole.** Another file of `specs/` is `Rattle.CRATE.specs.File`, and one of `proofs/` is `Rattle.CRATE.crate.proofs.File`. An AnTT file may also start a path at its own `mod` child.
- **`pub mod File` doesn't let a clause write `specs.File.name`.** Add `pub from File use *` to `specs/Lib.antt` for `specs.name`, or `pub use Rattle.CRATE.specs.File as file` for `specs.file.name`.
- **In a library's contract, `specs` is that library's,** also where a goal prints it. To cite `specs.utf8.encode`, import the path that its `specs/Lib.antt` gives for `utf8`, as above. A `ghost` block refuses `Rattle.core.specs.utf8`.
- **A `ghost` block can't import anything that is named like a library,** such as `text`, `native` or `std`. Rename it with `as`. Importing from those libraries is fine.
- **A named module needs a file of its own.** Only `mod _` may have an indented body.
- **A proof sees inside an `abbrev`.** For an `unfoldable` definition, it imports the name from the file that defines it, and has the line `unfolding NAME` under its signature. Any other stays shut outside its module, so prove a `pub` lemma beside it.

### Each clause

Clauses come after the signature and any `where`, in any order. [This crate](../tests/programs/by_hand/clauses/src/lib.rt) has one of each.

| Written | Means |
|---|---|
| `ensures sum { result.0 + result.1 ≡ n }` | A clause with a name, which a `requires` may have too. Its goal is `returns-clause-sum`, and a caller has it among the call's facts, as `.ensures.sum`. One with no name is `.ensures.value`. |
| `ghost limit: { ℕ }` | A parameter that only clauses see. The caller's `Invariants.antt` gives it, as in `below-ghosts = record { limit = 5 }`. |
| `total_if { forever ≡ false }` | It ends if that holds. A total caller has the goal `-ends`. |
| `panics_only_if { n ≡ 0 }` | If it panics, that holds. With `⊥`, it never does. |
| `canceled { n.new ≡ n.old }` | On an `async fn`: it holds if the future is dropped before it is ready. |
| `requires io { io.old ≡ [] }` | Of the caller's own system calls so far |
| `always io { specs.Own (λ calls. length calls ≤ 1) io.log }` | It holds after each system call that the function makes. |
| `ensures io { length io.new ≡ 1 }` | Of those calls, once it returns |
| `requires* { specs.bytes_at place size }`, `ensures* { .. }` | Raw memory that it takes, or gives back. These need [a proof by hand](BY_HAND.md) or [a hybrid starred-call proof](BY_HAND.md#hybrid-starred-clause-proofs). |
| `spec { λ run. limited_to (λ _ _. no_effects) this-clauses run }` | [A limit](#effects-and-allowances) or raw triple predicate on what the call does. The inner `λ` binds the call, and then each parameter. |
| `spec defaults { record { ends = ..; panics = .. } }` | Proves custom `total_if` and `panics_only_if` clauses are at least as strong as `#[total]`/`#[never_panics]` so total callers prove nothing extra. |
| `spec rows { λ ... row. .. }` | Raw separation-logic contract family for an `unsafe fn` whose ownership does not follow its signature types. |
| `for "x86-64-v3" { specs.body }` | On an `asm fn` only: verified machine code (as an AnTT `Body` term) for `"x86-64-v3"` or `"x86-64-v4+vbmi2+vnni+vpopcntdq"`. |

### Effects and allowances

Every contract desugars to a `spec { λ run. ... }` predicate on the call's run ([contract reference](../compiler/proving/statements/README.md)):

- **Effect algebra (`limited_to`):** `RattleGenerated.Prelude.Allowed` defines `no_effects`, `any_effects`, `panics`, `runs_out_of_heap`, `system_calls`, `call_named "openat"`, `call_on "write" 1`, `spawns`, `futexes`, `maps_pages`, `unmaps_pages`, `all_but E`, `only_if P E`, `panics_only_if P`, `at_some`, and `E₁ ∪ E₂`. `all_but runs_out_of_heap` rules out OOM aborts (including on `#[unconfined] main`, where it enters the final `IsVerified` verdict). A limit can stand beside `#[total]` or `#[never_panics]`, on a trait's method (binding every impl, in place of its marks: refused in a `#![never_panics]` or unconfined crate, and under `#![total]` each impl adds `#[partial]`), and on a closure ([`tests/programs/allowing/placed`](../tests/programs/allowing/placed/src/main.rt)), but not on an `async fn` or beside `spec rows`.
- **Crate-wide policies (`specs/Allows.antt`):** Exporting `abbrev pub allowances {𝓁} : List (String × Allowance {𝓁})` from `specs/Allows.antt` (re-exported via `pub mod Allows` in `specs/Lib.antt`) sets per-path-prefix budgets (`no_more`, `fallible_allocations`, `allocations`, `heap_aborts`, `calls_named [...]`, `only_calls_named [...]`, `fallible_calls_named [...]`, `unrestricted`). Calls staying within budget generate zero `-effects` goals. Custom `#[global_allocator]` crates require `("", fallible_allocations)`. `calls_named` also permits every heap operation; `only_calls_named` permits none, and `fallible_calls_named` all but the abort ([`tests/programs/allowing/budgeted`](../tests/programs/allowing/budgeted/specs/Allows.antt)). Policies, paths and call names may be constants from the crate's `specs`.
- **Multi-triple specs, `bounds-end`/`bounds-panic`, and `dyn` totality:** A `spec` may conjoin multiple Hoare triples (`×`), chosen per call site via the ghost argument `triple` in `Invariants.antt`, or conjoin `terminates run` / `performs_only allows run`. `total_if` and `panics_only_if` may cite `bounds-end` and `bounds-panic`, and a `spec` may cite the function's own `requires run ensures`. Putting `spec` on a trait method fixes its effect/panic bound even through `&dyn Trait` ([`tests/programs/triples/reports`](../tests/programs/triples/reports/src/main.rt)).
- **Thread accounts (`partial_triple`, `total_triple`, `acquiring`, `releasing`, `OnAccount`):** Functions and `Drop` impls that acquire, release, or transfer leveled locks or `Promise` debts use `acquiring`/`releasing` or `partial_triple`/`total_triple`. Closures that change the thread account use `F: FnOnce(..) + core::marker::OnAccount` (`F-FnOnce-call_once-rule`).
- **Universe-level polymorphism:** Items, impls, `Fn<m>`, and `fn<m>` may bind up to 8 extra universe levels (`pub fn f<level l, level m>() where l >= m + 1, logic l`, `{ max(a, b) }`) to quantify over `Type 1` objects such as Dedekind reals `ℝ` or higher-order predicates ([`compiler/proving/levels/README.md`](../compiler/proving/levels/README.md)).
- **Total indirect calls:** Function-pointer parameters expose `PARAM-fn` and `PARAM-fn-is_total` (or `the-fn` / `the-fn-is_total`), configured in `Invariants.antt` via `record { the-fn = .. }`. Trait objects expose `CallsEnd this-call x`, `CallsNeverPanic x`, `DropEnds this-call x`, and `DropNeverPanics x` ([`tests/programs/steps`](../tests/programs/steps/src/main.rt)).
- **Closures & `impl Trait`:** Local closures without written clauses automatically infer both `pre` (propagating body goals to callers) and `post`; write `requires { ⊤ }` to keep goals inside the closure or `ensures { ⊤ }` to disable inference. Written `FnMut` `ensures` refer to post-call captures as `after.x` and auto-append `keeps-x` (`after.x ≡ x`) for unchanged captures. Higher-order functions name closure members via `F-Fn.{pre, post, call-allows}` ([`examples/chunks`](../examples/chunks/src/lib.rt)), and functions returning `-> impl Trait` name concrete impl members via `result-Trait`.
- **Parameterized & instance `ghost` imports:** `ghost { from Rattle.app.specs.M {m + 1} T N use f };` works inside traits and `impl`s using enclosing type/const/level parameters, and importing an AnTT `instance` via `ghost { ... };` fills implicit instance arguments in clauses ([`tests/prover/imports`](../tests/prover/imports/src/terms.rt)).

A closure's clauses follow its result's type, and its body is then a block.

```rattle
let next = |n: u8| -> u8
    requires { n < 9 }
    ensures { result ≡ n + 1 }
{ n + 1 };
```

A claim that relies on a hash has to name the two inputs that might collide. For example, `result ≡ file ⊎ Collision` is always true if `Collision` only says that some two inputs share a hash, since some always do. Write `result ≡ file ⊎ Collide result file` instead, where `Collide a b` says that `a` and `b` differ but have the same hash.

### Invariants and models

A `ghost` field states a type's invariant. Code that makes or changes such a value proves it, and code that has one may assume it. An `impl Model` says what clauses see of a type, here a number in place of its fields.

```rattle
use std::marker::Model;

#[derive(Drop)]
pub struct Even {
    n: u8,
    ghost even: { n % 2 ≡ 0 },
}

impl Model for Even {
    ghost Value = { ℕ };
    ghost Even = { λ n. n };
}

impl Even {
    #[total]
    pub fn new() -> Even
        ensures { result ≡ 0 }
    {
        Even { n: 0 }
    }
}
```

A trait can have ghost members too, which its clauses name and each impl defines. This is from [a program's crate](../tests/programs/impl_trait/cards/src/lib.rt), and [the contract reference](../compiler/proving/statements/README.md#a-traits-methods) has the rules.

```rattle
pub trait Score {
    ghost value: { Self → ℕ };

    fn score(&self) -> u8
        ensures { result ≡ value self.now };
}

impl Score for Card {
    ghost value = { λ it. it.rank };

    fn score(&self) -> u8 {
        self.rank
    }
}
```

Advanced model, invariant, and ghost-state features:

- **`#[keyed_by(Trait)]`:** Keying a generic struct on a trait bound (such as `#[keyed_by(Ord)] struct Heap<T: Ord>`) prevents mixing incompatible named impls and lets `ghost` fields cite that bound's ghost members (`T-Ord.cmp`).
- **Additional `impl Model` hooks:** `ghost facts = { λ it. ... };` (proved once as `X-facts-by_hand` via `RattleTyping.Rules.StatedFacts.{by_decoding, by_first_field}`) automatically injects `x-facts` into every downstream goal in every crate without exposing private fields. `ghost given: { T } = { expr };` lets a model depend on const parameters or `#[keyed_by]` trait ghost members; `ghost any = { ... };` models types whose every variant recurses through `Vec`/`BTreeMap`/`Arc`/`Rc`/`Option`/`VecDeque`; `ghost reads_ends = { true };` opts out of hidden readers. Exporting `abbrev pub NAME-fields` in `specs/Lib.antt` enables `#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]` on modeled structs and enums; `X-map_values` + `X-read_maps-by_hand` let downstream crates prove `-settled`/`is_parametric` through generic hidden containers; `X-first_value`, `X-first_values`, and `X-integers` allow hidden/`Owns` types in cross-crate `static`/`const` items.
- **`ExactClone` & derived contracts:** Adding `K: core::clone::ExactClone` guarantees `x.clone() ≡ x` in generic code (required to clone keyed maps/sets). Derived `Default` generates `is_default` contracts, and derived `Debug` generates `shows` contracts.
- **Keyed interior mutability & ghost algebras:** Plain `Cell`, `RefCell`, `OnceCell`, and `Mutex` are opaque in contracts, but `core::cell::KeyedCell<T: HasKey>`, `core::sync::KeyedOnce<K, T: Suits<K>>`, and `std::sync::KeyedMutex<T: HasKey, L = Unleveled>` preserve a ghost key across mutation and sharing. [`core::algebra`](../library/core/src/algebra.rt) (`Algebra`, `Element<A>`) provides user-defined zero-cost PCM ghost state (`new`/`split`/`join`/`exchange`/`updated`) in safe code, and ready-made algebras: `AuthAdd` (a sum and its shares), `Frac` (N-way fractional shares), `OneShot` (chosen once), `MonoNat` (a count that only grows, and lower bounds of it), `Agree`, `Excl`, `GhostMap` (a map and its entries), and `Halves`/`Half`.

### Empty slots, in-place editors, and snapshots

A `std::slot::Slot<T>` is room for a `T`, with no flag. A clause sees an `Option T`, so a buffer that is partly full can be safe code. Its `put`, `get`, `get_mut`, `take` and `clear` are safe, and all but `put` require that it is full. `core::slot` also has `empty_array`, `from_array`, `take_array`, `values`, `values_mut`, `move_within`, `move_from`, `copy_from`, `clone_from`, `fill`, and `with_slots` (which safely turns `&mut [T]` into `&mut [Slot<T>]` for a closure whose postcondition restores `AreFull`). On the heap, `std::slot::Slots<T>` (`alloc::slot::Slots<T>`) is a verified `List (Option T)` buffer with `try_with_capacity` and `try_grow`, and `std::vec::Gap<T, A>` (`alloc::Gap<T, A>`) edits a `Vec` in place across three runs.

```rattle
pub struct Stack<T> {
    slots: [Slot<T>; 8],
    len: usize,
    ghost packed: { len ≤ 8 × specs.AreFullIn slots 0 len },
}

impl<T> Model for Stack<T> {
    ghost Value = { List T };
    ghost Stack = { λ slots len. specs.contents (specs.take len slots) };
}

impl<T> Stack<T> {
    pub fn pop(&mut self) -> T
        requires { 0 < length self.old }
        ensures { self.old ≡ self.new ++ [ result ] }
    {
        self.len -= 1;
        self.slots[self.len].take()
    }
}
```

`slot::empty_array()` makes the array, and `slot::values` lends full slots as a `&[T]`. [`core`'s specs](../library/core/specs/Unsafe/Slot.antt) have `AreFullIn` and `contents`. [The proofs](../tests/programs/by_hand/slots/proofs) take two lemmas on lists, and `Stack-is_parametric`, since the invariant [mentions a `T`](../compiler/proving/statements/README.md#invariants). A slot never drops its value, so a derived `Drop` leaks what is left.

A `std::cell::Seen<T>` is a snapshot that takes no space. After `let before = Seen::of(&x)`, `before.1` is the value that `x` had. A field can keep one, so an invariant or a model can speak of a value that the code no longer has.

```rattle
#[derive(Drop)]
pub struct Countdown {
    start: Seen<u32>,
    left: u32,
    ghost within: { left ≤ start.1 },
}
```

## Proofs

For most safe code, the compiler proves the part about memory and leaves you a list of named goals. It prints each open goal with the facts that you can use. `max` has one goal, and [its proof](../tests/programs/separate/a/proofs/Lib.antt) calls a tactic for each branch.

```antt
from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where

use Rattle.a.crate.needs as needs
from std.Logic use inl, inr

pub max {𝓁} : needs.max-needs {𝓁}
max = record { returns = λ known. elim known.if-x-y.branch [ inl way ↦ grind_qf | inr way ↦ grind_qf ] }
```

Here the crate is `a`. `Rattle.CRATE.crate.needs` has each function's goals, and `Rattle.CRATE.crate.given` has what `Invariants.antt` gives it.

A proof file that cites a goal starts with the first two lines, since contracts take the target as a parameter. They also take a universe level, so an answer binds `𝓁` and passes it on. The name after `mod` is `proofs` only in `Lib.antt`, and is [usually the file's own](../compiler/proving/statements/README.md#a-usizes-width).

One line in `proofs/Lib.antt` asks for [a default tactic](../compiler/proving/derivation/README.md#answers), which tries each goal that you haven't answered.

Write `?` for a part that is missing, and the build prints what it needs. A probe `{! e !}` is a hole too, and the error also says whether `e` fits. In a crate, `bazel run //PACKAGE:NAME.dev` stands for the primer's `antt check --allow-holes`. AnTT's `info`, `type` and `nf` work only on an AnTT project of your own.

To prove a fact once for several goals, state it in the body with `prove!`.

```rattle
let (left, right) = (a / 2, b / 2);
prove! { left + right < 256 };
left + right
```

That adds the goal `prove`, and later goals get its fact as `known.prove`. It is never run, and it is no part of the contract. It can also name an argument as it was on entry (`args.a`), a `&mut` variable's current value (`n.old`), or the syscall log in functions with `io` clauses (`io.old`, `io.now`). Caveats: a `prove!` in a function disables `f-by_hand`, and a `prove!` in a closure disables automatic `pre` inference. [Here are more examples](../compiler/proving/proof-terms/tests/examples/claims).

A loop's invariant goes in [`proofs/Invariants.antt`](../tests/programs/vec/app/proofs/Invariants.antt), with a decreasing measure if the loop has to end. An invariant sees what a `&` variable points to as its `.now` (and `now.v-initial` for the entry value of a variable changed in the loop), while a measure sees it directly. If a function mentions a type like `String`, its answers and invariants may have to take [that type's hidden part](../compiler/proving/statements/README.md#hidden-parts).

A recursive `f` that has to end gives a size there, as `abbrev pub f-size`. Each call within a cycle must strictly decrease the size. By default it must be independent of the last values of mutable references. If a trait's ghost member may read a last value, give an upper bound as well. For example, [this recursive function](../compiler/proving/proof-terms/tests/examples/recursion/size_bound/src/lib.rt) takes a ghost `fuel` and gives this bound in [its invariants](../compiler/proving/proof-terms/tests/examples/recursion/size_bound/proofs/Invariants.antt).

```antt
abbrev pub run-size-bound {𝓁} : (g : _) (ghosts : _) → given.run-size-bound-given {𝓁} g ghosts
run-size-bound _ ghosts = ghosts.fuel
```

The bound sees only the generics and ghost arguments. Omit either binder if the function has none of that kind. The goal `run-size-bounded` asks you to prove that the size at entry is at most the bound, given `requires` and `total_if`. The fuel itself can stay the same on every call.

That file also gives a call's ghost arguments. Inside `f-given`, `CALL-ghosts` sees only plain parameters (no lifetimes or type parameters); local variables still need a small helper function, but generic or lifetime parameters can be read directly by giving `f-CALL-ghosts {𝓁} : f-CALL-ghosts-given {𝓁}` as a standalone declaration in `Invariants.antt` (with a `CALL-ghosts-settled` goal, defaulting to `refl`). Where a call passes `core::marker::Brand` for a methodless ghost trait, `Invariants.antt` instantiates that trait's members from the caller's plain arguments (such as `Brand-Opening = λ args. record { total = args.total }`), as in [`tests/programs/keyed/bank`](../tests/programs/keyed/bank/proofs/Invariants.antt) and [`ghosts`](../compiler/proving/proof-terms/tests/examples/ghosts/proofs/Invariants.antt).

Additional prover hooks in `proofs/` and `specs/`:

- **Prefix-scoped tactics (`PREFIX-default_tactic`):** `pub ruleset m-default_tactic = (...)` in `proofs/Lib.antt` applies to every proof name matching the longest prefix `m`, avoiding global ruleset blowup ([`tests/prover/tactics`](../tests/prover/tactics/proofs/Lib.antt)). Public submodules of `proofs/Lib.antt` can export `f` or `f-GOAL` directly without re-exporting them in `Lib.antt`.
- **Loop bounds, partial-function measures & settled sizes:** Like `f-size-bound`, `f-loop-i-bound` supplies an initial upper bound when a measure depends on generic `&mut` end values; `f-loop-i-measure` gives a measure for a single loop under a leveled lock inside a partial function; `X-size-settled` proves once per generic recursive type that its size is independent of `&mut` ends (`RattleStatements.Proofs.Settled.by_induction`).
- **Short slices & stable goal contexts:** `NAME-short_slices : Unit {0}` in `Invariants.antt` tells proofs that slices of non-ZST structs/enums/references fit in `isize`. Factor large goal proofs into helper lemmas taking `known : needs.f-at-GOAL`.
- **Detached trait specs & test-only proofs:** `specs/Impls.antt` can supply omitted ghost members or replace default ghost members for any trait impl (including macro-generated impls), while `proofs/Impls.antt` is wrapped opaquely so proof edits do not recheck downstream crates. Test-only specs and proofs live in `specs/ForTests.antt`, `proofs/ForTests.antt`, `proofs/Invariants/ForTests.antt`, and `proofs/Impls/ForTests.antt`.

Code that uses raw pointers is [proved by hand](BY_HAND.md) in separation logic, which is much more work. For safe functions calling a single starred helper (such as `thread::spawn`), [hybrid starred-clause proofs](BY_HAND.md#hybrid-starred-clause-proofs) (`f-CALL*-rest`) avoid proving the whole function by hand. For now, [some safe code](../compiler/proving/derivation/README.md#when-you-prove-by-hand) still needs a hand proof, such as [a `join` that has to end](../library/std/README.md#threads-and-locks).

### A loop

This function is in a crate named `spikes`, whose `specs.above` counts a list's numbers that are above a limit.

```antt
abbrev pub above : ℕ → List ℕ → ℕ
above _ [] = 0
above limit (x ∷ rest) = cond (ltb limit x) 1 0 + above limit rest
```

```rattle
#[total]
fn count_above(readings: &[u32], limit: u32) -> usize
    ensures { result ≡ specs.above limit readings.now }
{
    let mut count = 0;
    for &x in readings {
        if x > limit {
            count += 1;
        }
    }
    count
}
```

Here is its `proofs/Invariants.antt`. The loop is named after its variable, and `x-iterator` is the list of what is left. The first half of the invariant gives the `ensures`, and the second shows that `count` doesn't overflow. The default tactic proves each goal.

```antt
from RattleGenerated.Prelude use ThisTarget
mod invariants ⦃this_target : ThisTarget⦄ where

from Rattle.spikes.crate.given use count_above-given
from Rattle.spikes.specs use above
from Prim.Native.Nat use ℕ, ◌+◌, ◌-◌, ◌≤◌
from native.List use length, take
from std.Path use ◌≡◌

abbrev pub count_above {𝓁} : count_above-given {𝓁, _}
count_above = record {
  loop-x = λ now. (now.count + above now.limit now.x-iterator ≡ above now.limit now.readings.now) × (now.count + length now.x-iterator ≤ length now.readings.now);
}
```

This loop needs no measure. One that does has a second field, such as `loop-index-measure = λ now. length now.bytes - now.index`.

### Axioms

By default a proof can use no axiom. To allow excluded middle or choice, list it in the crate's rule:

```
rattle_library(name = "shapes", axioms = ["Prim.Axiom.lem", "Prim.Axiom.ac"])
```

`lem` is only for propositions, and `ac` only for sets. AnTT's `crates/antt-elab/prelude/Axiom.antt` states both.

Each crate above this one has to list those too, as does its `rattle_test`. The verdict prints each one's name and type, and writes that list to `NAME.verdict.axioms`. A test's list is `NAME_harness.verdict.axioms`, for its tests with `io` clauses too. [The threat model](THREAT_MODEL_DETAILS.md#with-axioms-in-proofs) says what that verdict trusts.

A `rattle_logic` lists the axioms that its libraries use or declare, and a crate may list those by their whole names. An axiom can't be in a named block, so give that block a file of its own. A crate can't declare its own. Run by hand, a step that lists a library's axiom needs `--checked-logic`. [This example](../tests/prover/axioms/BUILD.bazel) adds AnTT's classical reals, and a library with an axiom.

## The language

### Operators need a proof

| You write | You prove |
|---|---|
| `a + b`, `a - b`, `a * b`, `-a` | It doesn't overflow. |
| `a / b`, `a % b` | `b` isn't zero, and the quotient doesn't overflow. |
| `a << n`, `a >> n` | `n` isn't negative, and is less than `a`'s number of bits. |
| `a[i]` | `i` is in bounds. |
| `&a[i..j]` | The range fits, and on text it falls on characters' boundaries. |
| `n as u8` | The number fits. |
| Arithmetic on `f32` or `f64` | The result isn't a NaN. |

None of these is checked at run time. Use `wrapping_add` and the like to wrap, and `std::num::MaybeNan<f64>` to allow a NaN. `num::casts::FloatCast` casts a float to an integer by saturating. A float literal with no suffix is a `MaybeNan` where one is expected, as in `m * 2.0`, but not `2.0 * m`.

Only the operators and `f64::sqrt` have that goal, so an `f64` can still be a NaN in a proved program. For example, `mul_add`, `hypot`, an iterator's `sum` and a generic `Add` can each give one. `MaybeNan::new` takes an `f64`, and `MaybeNan::<f32>::new` an `f32`. A float argument may be a NaN, so the default tactic doesn't prove even `a * 2.0`. [This function](../tests/programs/quadratic/roots/src/lib.rt) has clauses about floats, and [here](../tests/programs/quadratic/roots/proofs/NoNan.antt) is its proof.

### A type is linear unless it has `Drop`

A linear value has to be used up, and letting it go out of scope is an error. With `#[derive(Drop)]` it is dropped there instead, and `Copy` types need nothing. Generic code that drops a `T` needs `T: Drop`. A pattern that names every field uses the value up, and its `_` fields are dropped when the value would have gone out of scope. This doesn't rule out a leak, since safe code can leave a linear value in a cycle of `Rc`s, a static or a `Slot`.

A `match` uses up a linear enum only if each arm takes its linear fields. That includes an arm that panics, so write `Some(_rest) => unreachable!()`. A `for` loop drops its iterator, so take linear items with `while let`.

A recursive type's derived drop is total only if you mark the type `#[total]`, or its crate, and give its size in `proofs/Invariants.antt`, as in [`Tree-impl-Drop-drop-size`](../tests/programs/separate/c/proofs/Invariants.antt).

```rattle
#[derive(Drop)]
struct Pause {
    is_over: bool,
}
```

That derive asks `Drop` of each type parameter, even one that is only in a `PhantomData`. `#[derive_where(...)]` works on all 9 built-in derivable traits (`Clone`, `Copy`, `Default`, `Drop`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`) and strips all type-parameter bounds; it does not support selective per-parameter bounds or macro derives (such as `Debug`).

A destructor is `fn drop(&mut self) { .. }`. Only the compiler calls it, and it then drops each field, so a type with a linear field can't have `Drop`. Nothing can move a field out of a type with a destructor, so use `mem::take`, an `Option` or `ManuallyDrop`. To consume a container of linear items, [take its parts and call the unsafe `mem::forget_linear`](../tests/programs/linear/src/main.rt). If the type has a `pin` field, write `&pin mut self`.

`fn drop(&mut self);`, with no body, only drops the fields, so a pattern that names every field can still take the type apart, as in `let Holder { bytes, rest: _ } = holder;`. A field can't be moved by itself. Use it in place of the derive when a drop needs its own bounds or contract. Otherwise it counts as a destructor, so the type can't be `Copy`.

### A panic aborts

Nothing unwinds, no destructor runs, and the process dies by `SIGILL`. Most of the library's panics print a message to standard error. `panic!` and `assert!` print one only in [an unconfined crate](#contracts), and only there do `expect` and `unwrap` show a value. `#[unconfined]` on `main` doesn't make a crate one.

A stack overflow prints nothing, and dies by `SIGTRAP`.

### Generic code is compiled once

A generic function takes its types' sizes and methods at run time. It is also proved once, for every type that meets its bounds.

An executable reserves 256 MiB of address space for the tables that hold those, and its rule's `table_space` sets how much. Under a `ulimit -v` that is too low for that, it dies by `SIGSEGV` with no message. Tables are never freed, and a program that fills that space aborts, even a proved one. A function that keeps the values of many opened `dyn`s at once may need [a table for each combination of their types](../compiler/backend/abi/tables/README.md). A block around each opening avoids that.

A build picks how deeply types may nest, with `--//bazel:max_type_depth` (`--max-type-depth` on the compiler's command line). The default is 128, and all of a program's crates share it, so a step refuses code that was built with another. Generic code that lays out a deeper type, or one that is too large or contains itself, aborts as it runs. A recursion may grow its types until then, or until a function's generic arguments nest twice that deep. Each impl behind a bound counts as a level there, so a recursion that adds three impls with each call aborts after about 85 calls. A crate's proof holds for the build's depth and any larger one, or from its rule's `needs_type_depth` up.

### The compiler may give up

A macro, a constant or a search for an impl may never end, so the compiler stops at a limit and refuses the crate. The error names the option that raises the limit, such as `--max-macro-depth` (`--//bazel:max_macro_depth` in Bazel), and `rattle --help` lists them all. Crates may be built with different ones, and we know of only one that changes what a crate means: when `--max-implied-bounds` runs out, a `for<'a>` bound can silently be stated in another form. In the cases that we tried, AnTT refuses a call between two crates that disagree on it, as a "compiler bug".

AnTT also stops, after 50 million steps on one declaration. A crate's size alone hardly gets there, but a very large function or a slow tactic can. `--max-proof-steps` (`--//bazel:max_proof_steps`) sets another limit for the whole build:

- AnTT notes the limit in all that a proof step leaves, and reuses only what was made under the same one. So the logic, the standard library and every crate of a program are proved again under a new limit, and a step refuses to use contracts or a theorem that were made under another. Giving the default as a number changes nothing.
- No proof is accepted that AnTT's rules don't allow. But what a tactic finds can depend on the limit, and an axiom's statement may leave a part for AnTT to fill in, which is [a known gap](../../antt/docs/soundness-record.md) (C116). A verdict therefore says so if it was reached under another limit than the default, and describes its axioms as they are under that limit. State an axiom with nothing left to fill in.

### Every type has a size

A `&[T]` or a `Box<dyn Trait>` is a library struct of two words. `str`, `[T]` and `dyn Trait` aren't types, so they can be the argument only of an item that has a form for them. Any crate can give its own pointer or wrapper type `dyn` support via `#[dyn_form(X)]`, `#[tail_form(X)]`, and `#[tail_ref_form(X, O)]` together with `core::object::{Table, FromSized, DynDrop, tail}` (`#[str_form]` and `#[slice_form]` are library-only); see [`tests/programs/owner`](../tests/programs/owner/pointer/src/lib.rt) and [`tests/language/tails`](../tests/language/tails/src/main.rt).

Rattle does not enforce Rust's object-safety restrictions on `dyn Trait`: `final` methods and `Self`-taking or `Self`-returning methods (such as `dyn Clone` or `dyn PartialEq`) work by opening the `dyn`'s existential hidden type on the stack ([`tests/language/README.md`](../tests/language/README.md)). Inside an `async` body, a `dyn` method returning a `Drop` future (declared outside the Rust dialect as `fn f(&self) -> impl Future<Output = T> + Drop` rather than plain `async fn`) is auto-boxed as `Pin<Box<dyn Future>>` so it can be `.await`ed. Any function that opens a `dyn` in this way is always compiled with the baseline generator in every build (so keep hot loops out of it), and generated proofs do not cover `dyn`s with non-default ghost members.

### Threads

- A plain `Mutex` needs no proof, and may deadlock. A `Mutex<T, Leveled>` or `RwLock<T, Leveled>` may be given a number, its level, which is a ghost argument of `with_level`. [`Invariants.antt`](../tests/programs/counter/proofs/Invariants.antt) gives it, as in `with_level-locked-ghosts = record { level = some 0 }`. You prove that such locks are taken from the highest level to the lowest, and that each guard is dropped or unlocked. Only a program whose `main` is `#[total]` is proved free of deadlock. Such a `main` can't read or write, so its only output is its exit status. Export `pub main-lock_limit : ℕ` from `specs/Lib.antt` to override `main`'s default `2^32` lock limit.
- Levels help in partial and async code too. While a lock with a level is held, every call must be total, so the proof catches taking it again, or waking or dropping a `Waker` under it.
- `Condvar::wait` requires an unleveled mutex; with a `Leveled` mutex or `KeyedMutex`, wait via `Condvar::listen` (partial). A `KeyedMutex<T, Leveled>`, from `with_level`, is locked by `lock`, `guard.with(..)` and `guard.unlock()`, which are total under `specs.MayLock`. For **total (deadlock-free)** condition-variable waits, use [`std::sync::promise`](../library/std/src/sync/promise.rt) (`with_brand`, `Condvar::promise`, linear `Promise`, `Waiter`, `Flag`, and `Promise::spawn` using `OnAccount`).
- `std::thread::join` / `join_with_stack` give fork-join with plain postconditions; `Scope::defer` / `Deferred` support verified scoped thread pools; `spawn_detached` is total under any lock; `spawn_endless` spawns non-terminating background threads; `core::sync::{SetOnce, TakeOnce}` provide lock-free write-once and take-once cells.
- Thread-local destruction order is declared with `#[thread_local(uses(A, B))]` / `#[uses(A)]` and `access::thread_local!` (total `replace`, usable in destructors where `std`'s `LocalKey::with` is partial). Functions can pin liveness requirements with `AreAlive [ types.POOL-stage ] this-call` and allow higher-level exit locks with `MayLockAtExit specs.NAME-exit_level this-call`.
- Dropping a `JoinHandle` detaches its thread.
- A `Relaxed` atomic acts as an acquire or a release.

### Vectors

`Simd<T, N>` has `N` lanes, a power of two up to 64. Its operators need no proof: integers wrap, and a shift takes its amount modulo the width. So unlike a lone `f32` or `f64`, a lane may become a NaN, with any bits.

A clause sees the list of its lanes, and each contract says [what happens in one lane](../library/core/specs/Numbers/Simd.antt). A comparison gives a `Mask`, and that file's `bools` says which of its lanes are set. Your `specs/` imports what it needs of these, as [here](../tests/prover/vectors). [A ruleset](../tests/library/simd/contracts/proofs/Lib.antt) proves simple goals.

A cast from or to floats works a lane at a time. `simd_swizzle!` calls `swizzle` or `shuffle`, which panic at an index past their vectors, as `extract` does. Such a call is one operation if its types are known and its indices are literals, and otherwise works a lane at a time. `reverse`, the rotations, `interleave` and `deinterleave` use such operations on 8 bytes whose lanes have 8 bits, on 16 bytes, and on 32 bytes (except `usize`). For a table lookup, `swizzle_dyn` takes its indices as a vector and gives 0 for one that is past the end, and `swizzle_dyn_within` does that in each block of lanes. Lanes of `usize` have no casts or arithmetic.

An integer `/` or `%` works a lane at a time, and panics at a divisor of zero. `strict_add` and `strict_sub` panic where a lane overflows, and the `unchecked_` forms require that none does, so [their results are exact](../library/core/specs/Numbers/Lanes.antt).

Code that is generic in the count needs `LaneCount<N>: SupportedLaneCount`. Code that is generic in the lanes also needs `T: Lanes<N>`, and a bound for each operator.

### Other rules

- Each impl of a trait verifies the provided methods that it inherits, which can take a lot of memory for a large trait. If no impl overrides a method, mark it `final` to avoid this.
- If a generic call is refused over a bound like `F: Fault<Halves<S>>`, try stating the inner type's bound before it, as in `where Halves<S>: Source`.
- Calling an `F: Fn(u8)` has a goal for that closure's `requires`, unless `F: Unconditional`.
- A written `PartialEq` or `Ord` states its function in `specs/Impls.antt`, and proves its laws in `proofs/Impls.antt`.
- `unsafe` marks where the borrow checker isn't enough and safety is shown in the logic, as in a `Drop` impl with `#[may_dangle]`.
- A function assumes that the borrows in each of its type arguments last through the call. One that marks a type parameter `#[may_dangle]`, or whose impl does, doesn't assume it of that one. So it can pass that type only for parameters that are marked too. It can't call a function pointer or a `dyn` that mentions that type. It may call the methods of a bound that mentions it, except in a `drop`, which may only drop it. A destructor's callers may still have to keep `T` alive if a bound with an associated type names it, as `V: Visit<Item = T>` does.
- A type holds the impl of each of its bounds that has an associated type, and two routes to one impl can make two types. So `struct Map<R: Region>(R::Place)` may not pass through a `dyn Survey<R>`, a trait whose bounds name each other, or a second subtrait of `Region`. In the first two, nor may an associated type itself. Make each associated type a parameter, as in `struct Map<Place>(Place)` and `trait Survey<R: Region<Place = Place>, Place>`.
- `repr(packed)`, `repr(packed(N))` and `repr(C)` on an enum with fields give the layout that Rust gives, or are refused. A field whose layout depends on a type parameter is refused in both.
- A packed struct's field can't need more alignment than `N`. A reference to any of its fields is fine.
- The discriminants of a `repr(C)` enum are written as `isize`, as in Rust, and each has to fit a C `int`. `repr(C, u8)` and its like take that integer instead.
- A `repr(C)` enum starts all its variants' fields at one offset, after the tag, so [each variant's first field has to lie there](../tests/dialect/c_layouts/src/main.rs) by its own alignment. If one's doesn't, start that variant with a `[u64; 0]`, or an empty array of whatever type has the largest alignment.
- `include_str!` takes a path from the file that it is in. It can't leave the crate's folder. Either slash separates.
- A contract ignores the `where Self: 'a` of an associated type with a bound, such as `type Edges<'a>: Iterator`, if its trait has a method that takes a closure over that type. So generic code may get no proof when it passes such an impl at its own parameter `W`. Write `W: 'static`.
- Pinning is part of the language, so a future is polled through `&pin mut`. A field of a pinned value is pinned if it is marked `pin`. A type can be `Unpin` only if those fields are. It doesn't get that from one if any impl of `Unpin` for that field's struct or enum, or for one inside it, names `'static`, repeats a parameter, relates two lifetimes, or has a function pointer, a `dyn` or an associated type in its header. In a proved crate, one with such a field and an `impl Owns` must not be. A variable that has been pinned can't move, unless its type is `Unpin`. A closure can't pin a variable that it captures.
- A `pin` parameter takes its argument where it lies, so the argument may already be pinned. An `async fn` with one has a linear future, and can only be called by name. As a value, any other such function takes the argument by value, and its `impl Trait` result needs `use<>`.
- `pin!` moves a value to a temporary, and gives a `&pin mut` of that.
- `Box::pin` pins a value on the heap, `as_mut` lends it, and `set` drops it in place for another. `Pin` is only an alias: `Pin<Box<T>>` is `PinBox<T>`, and `Pin<&mut T>` is `&pin mut T`. Either may point to a `dyn`, and be upcast. `Pin::new` pins a pointer to an `Unpin` value. A `&pin mut` of a future is a future, and so is a `&mut` or a `Box` of an `Unpin` one, unless that is a `dyn`.
- `&pin const T` is a shared pinned reference, and taking one pins its place. A `&pin mut T` coerces to it, and it coerces to `&T`. In a clause, what it points to is `x.reference.now`.
- A pinned reference to an array coerces to `&pin mut [T]` or `&pin const [T]`. Its elements are pinned, and are reached by index.
- A linear value can't live across an `await` in a `Drop` future (including any `async` block), since the future may be dropped there. Marking an `async fn` `#[linear]` (or giving it a linear or `pin` parameter) suppresses its `Drop` impl so its future is linear and **can** hold linear values across `.await`. Native `.rt` rejects `#[linear]` on non-`async` functions. Custom `Future` impls also define `fn finish(pin self);` plus ghost members `reaches`, `finished`, and `suspends` ([`core/src/future.rt`](../library/core/src/future.rt)). Patterns support `pin` and `ref pin mut` bindings.
- `do { body } finally { cleanup }` evaluates `body` and runs `cleanup` on every exit (`return`, `break`, `continue`, `?`, and `.await` cancellation); `cleanup` cannot `return`, `break`, `continue`, or `.await`. Works with linear types.
- `impl !Send for T {}`, `impl !Sync for T {}`, and `impl !Unpin for T {}` opt a local type out of those auto-traits unconditionally.
- **Attributes:** Structs and enums accept `#[repr(align(N))]` (power of two up to 4096), `#[repr(transparent)]`, `#[repr(C)]` on structs (preserving written field order) and enums, `#[repr(packed)]` and `#[repr(packed(N))]` on structs, `#[repr(u8..u64 | i8..i64 | usize | isize)]` on enums, `#[default]` (on unit enum variants for `#[derive(Default)]`), and `#[non_exhaustive]`. Functions accept `#[track_caller]`, `#[cold]`, and `#[inline]` / `#[inline(always)]` / `#[inline(never)]`. Closures accept `#[cold]` and `#[inline]` too, for the function made from their body. In `.rt` files, `#[track_caller]` is refused where something else fixes the signature: on `main`, tests, trait and trait impl methods, and `async`, `unsafe`, `asm`, foreign or `extern` functions. There, a statement also can't discard a non-`()` value whose function, type or trait (behind `impl` or `dyn`) is `#[must_use]`, nor the output of a `#[must_use] async fn`. `let _ = ..` discards it on purpose. In a trait's impl, put `#[must_use]` on the trait's method instead. `.rs` files accept all of these, as Rust does. Crates accept `#![edition = "2026"]`.
- **Late-bound linking & FFI:** `unsafe extern "Rattle"` declares functions and zero-sized ghost types defined by a downstream crate via `#[unsafe(defines(path))]` (used by [`global`](../library/global/README.md) and `#[global_allocator]`). `unsafe extern "C"` (`safe fn`, `#[link_name]`, `#[unsafe(no_mangle)]`, `#[unsafe(export_name)]`) and `#[rust_path = "..."] extern "Rust"` (`#[rust_name]`, opaque boxed types, `rattle shims`) produce conditional MIR verdicts (`IsVerifiedBeside`) when listed in `axioms` ([FFI README](../compiler/backend/abi/ffi/README.md)).
- **Pre-mounted AnTT libraries & float solvers:** Every crate's default `//bazel:logic` in this repository already mounts `std`, `native` (including `native.Bool.eq_of_all_below` for one-`refl` finite-table proofs, `native.Int`, `native.Rat`, `native.Fin`, `native.Gcd`), `text`, `reals`, zero-axiom `solver` (reflective `ring`, `field`, `field_simp`, `ideal`, `linarith`, `nlinarith`, `normal`, `NormNum`, `tauto`, `order`, and `OrderLaws` positivity/monotonicity), `collections`, `seplogic`, and [`RattleFloats`](../logic/floats/README.md) (`Solve.Rat`, `Solve.Real`, and symbolic error-cancellation verifier `Tracking`/`Code`/`Report`, with `.For binary32` for `f32`). Downstream `snek` wiring in `kixel-ai/snek`'s `rattle/steps.py` is separate. `//antt:reals_classical` can be added via `rattle_logic`.
- **Additional stdlib primitives:** Beyond `core`, `alloc`, and `std`, `rattle/library/` includes [`arena`](../library/arena/README.md) (lock-free & local bump arenas), [`bump`](../library/bump/README.md), [`heap`](../library/heap/README.md) (`trim`, `release_kept`), [`os`](../library/os/README.md), [`access`](../library/access/README.md), and [`global`](../library/global/README.md). Notable verified APIs include fallible `try_*` collection methods & `Zeroable`/`Vec::zeroed`/`ExtendZeroed`, `core::slice::{are_bytes, pairs_mut, chunk_at_mut, copy_run, fill_bytes, fill_copies, get_disjoint_mut, words::{find_byte, rfind_byte}, sort::{sort_stably, spare_len, sort_heap}}`, unsigned `carryless_mul`/`bit_deposit` (`pdep`)/`bit_extract` (`pext`)/`funnel_shl`/`funnel_shr`, `core::simd::{sha256, Elementary, ToBytes}`, `Simd::*_faithful`, 17 proved `f64::*_nearest` functions, safe `hint::prefetch` & verified `hint::assert_unchecked`, `std::fs::logged`, `StdinSession`/`StdoutSession::end`, vectored/cmsg `std::io::{read_vectored*, write_vectored*, send_message*, receive_message*, pipe}`, `std::signal::Signals`, `std::net::dns::Resolver`, `Instant::try_now`, `std::env::{try_args, var_bytes}`, and [`RattleReordering`](../logic/reordering/README.md).
- An `async` block captures as a closure does, and [takes an `async fn`'s clauses](../tests/programs/blocks/src/main.rt). It can't capture a linear value, and it outlives only what its function's type parameters do. There are no generators.
- An `async` closure is a closure that returns such a block, which takes the arguments. It can't lend its captures yet. So it is `FnOnce` if it changes one, and if it is `move`, it can't change a copy or only read what has a destructor, unless it is passed as `FnOnce`. With `|x: &T|` each call picks its lifetime, which the output can't have. It takes no clauses, and there is no `AsyncFn`.
- Polling an `async fn`'s future after it was ready panics.
- `#[total]` on an `async fn` says that each poll ends. A loop's measure needn't fall in a turn that awaits a future whose `suspends` is true.
- A future is `Send` or `Sync` if its arguments are, and all that it holds across an `await`. A variable that was ever borrowed counts to the end of its block. A returned `impl Trait` likewise goes by its real type. So editing a body can break a caller.
- That test doesn't see lifetimes. So a held type's `unsafe impl` can ask `T: 'static` only of a type with no lifetime, and can't have a bound such as `F: Fn(&u8)`. It may repeat the `T: 'a` that a field `&'a T` implies.
- A returned `impl Trait` is `Unpin` only if it says so.
- A crate that calls an `extern "Rattle"` function with an `impl Trait` parameter gets no unproved O3 object of its own. `rattle build -O3` works.
- To prove that a future is sent, each value that it has lent by `&` across an `await` has to be `Sync` too. If it isn't, lend it by `&mut` first, as in `write((&mut connection).name()).await`. The same goes for sharing one, and then what it holds may also have to be `Send`.
- A future holds those that it awaits, so an `async fn` can't await itself, and a chain of awaits counts toward the type depth. An `async fn` that hands its future on to another wrapper, or awaits it in a branch or through `pin!`, doubles its size, so many of them can overflow the stack.
- A returned `impl Trait` holds the impls that its function was given, so its size multiplies as such calls nest. About 12 that take an iterator may nest, or 9 that take a closure, and about 6 in a closure's type or in a proved build. A function that isn't generic starts the count again.
- A type that holds itself isn't `Send` or `Sync` if a field's `unsafe impl` has a bound such as `T: 'static`. It can also lose them if a field's type holds a supertrait's associated type. Any type can, if one impl's associated type holds another's.
- The future of `async fn f` has the path `f::future`, so a module `f` beside it can't have that item. Likewise, a generic associated type can't have the name of one of its trait's methods or constants.
- A tuple or a parameter list may have any length. Every 16 fields count as one level of type depth. A `dyn` may list 16 traits, counting `Drop`.
- A type such as `struct S<I: Iterator>(I::Item)`, which holds an impl for its argument, isn't `Any` if that impl comes from a bound or an `impl Trait`, or clones a tuple or an array. It could have two ids.
- Any crate may write [a named impl](../tests/programs/orders/README.md), such as `impl Ord for Point as ByX`.
- [An `asm fn`](../logic/assembly/README.md) has machine code that is proved to meet its contract.
- Two bounds can't name each other's associated types. Name one of those types by a new type parameter, as in `A: Pair<X = B::Y, Y = T>, B: Pair<X = T>`.
- An iterator can override only `size_hint`, `nth`, `nth_back`, `count` and `last`.
- Inference asks for an annotation when a bound and an impl could each decide a type, except in `value.method()` and `T::function`. No impl decides what a `&_` or a `Box<_>` points to, since that could be a slice or a `dyn`.
- [The borrow checker](../compiler/borrowck/README.md) follows a loan path by path (Polonius-style fallback), supports an unheld-loans pass for returned `impl Trait + 'a`, ranges `for<'a>` only over well-formed lifetimes, and defers GAT `where` clauses to call sites.

The READMEs of [`core`](../library/core/README.md), [`alloc`](../library/alloc/README.md), [`std`](../library/std/README.md), [`arena`](../library/arena/README.md), [`bump`](../library/bump/README.md), [`heap`](../library/heap/README.md), [`os`](../library/os/README.md), [`access`](../library/access/README.md), and [`global`](../library/global/README.md) describe the libraries.

## Exporting MIR

Use `rattle verdict --mir` to write the checked program for another backend, in the format
described above. These two options are independent and leave that format unchanged. Neither
takes a verdict with `--axiom`, and `--mir-opt` takes no program with `asm fn` machine code.

* `--mir-opt scalarize` or `--mir-opt=scalarize` runs the whole-program MIR optimizer
  after the verdict. Inlining, specialization and loop unrolling can expose more places
  for promotion and splitting to replace with scalar locals. Pass each crate's
  `--bodies FILE` to honor its inline and cold hints. Without a file the optimizer
  treats those functions as unmarked. Some bodies may stay unchanged. Use `--notes` to
  see which functions the optimizer gave up on and why.
* `--mir-metadata FILE` on the verdict writes optional facts about the serialized bodies.
  On its own this can describe stack projections. To include facts about arguments, also
  use `--mir-metadata FILE` on each relevant theorem step. It writes a separate binary
  evidence file without changing the theorem. Supply each such file to the verdict with
  `--mir-evidence FILE`. The verdict rejects stale or duplicate evidence for a function.

For a standalone program, with the usual logic and crate options, run

```sh
rattle bodies --crate-name app --output app.bodies app.rt
rattle theorem --crate-name app --output app.theorem --mir-metadata app.evidence \
    "${logic[@]}" app.rt
rattle verdict --crate-name app --output app.mir --mir --mir-opt scalarize --notes \
    --bodies app.bodies --mir-metadata app.meta --mir-evidence app.evidence \
    "${logic[@]}" app.theorem
rattle interpret --mir --crate-name app --output app.result app.mir
```

`interpret --mir` reads one `proved-mir` file without machine code and checks its header, limits
and entry point. The
interpreter ignores the sidecar. Without `--mir`, it still takes per-crate MIR files.

### MIR metadata version 1

The file is ASCII with one space between fields and one newline after each line. All numbers
are unsigned decimal. A header and final `end` enclose zero or more records in this format.

```text
rattle-mir-metadata 1 CHECKSUM
noalias FUNCTION PARAMETER
inbounds FUNCTION STATEMENT
end
```

`CHECKSUM` is the MIR file's stored checksum (the last eight bytes read big-endian).
`FUNCTION` is the function's 64-bit MIR item ID. A `noalias` record refers to one zero-based
MIR parameter for the entire call. An `inbounds` record covers the place projections of one
load, store, address calculation or variant read. Count statements from zero in MIR preorder,
including each enclosing statement before its bodies, true before false, and switch arms in
order before the default. A missing record grants no optimization.

For example, `fn copy(x: &mut u32, y: &mut u32) { *x = *y; }` can get a `noalias`
record for each argument. `fn apply(x: &mut u32, key: &u32) { *x ^= *key; }` can get one for
`x`. Reads through shared integers and integer arrays, and checked accesses to integer slices,
don't prevent a `noalias` record on a separate mutable reference. Shared references get no
record themselves. An indexed slice access can get `inbounds` when its index
is checked against that slice's length, including inside a loop. A slice argument is
an aggregate and gets no `noalias` parameter flag.

Validate the MIR and the complete sidecar, including its version, checksum, record kinds and
indices, before using any fact. Discard stale, malformed or unsupported metadata. See
[the trust boundary and derivation rules](THREAT_MODEL_DETAILS.md#mir-export-metadata).

## Output for tools

These are for agents and scripts. Without their options, every step prints and exits as before.

### Errors as JSON

`rattle build`, `contracts`, `theorem` and `verdict` take `--diagnostic-format json`. The step then writes one JSON document on one line of standard output, whether it succeeds or fails. The usual text still goes to standard error, and the exit status is the same. `--diagnostic-format text` is the default. An argument that the step refuses is reported only as text, since the report starts once the arguments are read. `--incremental` and `--watch` refuse the option, because their standard output has a line of `ok` or `failed` for each build.

| Key | Holds |
|---|---|
| `version` | `1`. It changes when a key goes away or means something else, and not when one is added |
| `error_count` | How many errors there are, or 0 if the step succeeded. `diagnostics` has only the first ones, as the text does |
| `diagnostics` | The errors in the order of the text, or the warnings of `--weak-contracts` |

Each diagnostic has these keys:

| Key | Holds |
|---|---|
| `severity` | `error` or `warning` |
| `kind` | One of the kinds below. More may be added |
| `message` | The text, without `error:`. Its first line is the summary, and a proof's open goals are on the others |
| `location` | `null`, or `{"file", "start_byte", "end_byte"}`. The bytes count from 0 in the file on disk, and the end is the first position after. Code that a macro wrote has the place of the call |
| `macro_expansion` | Such places again, for code that a macro of this crate wrote: where its rules have the code, and then each call in a macro's rules that led there. The innermost is first |

An empty `location`, where both ends are equal, stands for the item that starts there.

| `kind` | An error in |
|---|---|
| `syntax`, `resolve`, `type`, `trait`, `borrow`, `elaboration`, `lowering`, `compile` | Compiling the source |
| `antt` | An AnTT file, or a clause that AnTT refuses |
| `goal` | A proof that is missing or fails. `message` lists the open goals |
| `statement`, `unsupported` | Stating or proving something that the prover can't express yet, or stale contracts |
| `io` | The use of an unconfined function |
| `typing` | The check of a theorem's MIR |
| `link` | Linking a verdict's theorems |
| `internal` | The compiler |
| `general` | Anything with no place, such as a file that can't be read |
| `weak-contract` | Nothing: this is the warning below |

```json
{"version":1,"error_count":1,"diagnostics":[{"severity":"error","kind":"type","message":"expected `u8`, found `bool`","location":{"file":"src/lib.rt","start_byte":18,"end_byte":22},"macro_expansion":[]}]}
```

### Contracts that say nothing

`rattle theorem --weak-contracts` also asks AnTT two questions of each function's contract, and warns on standard error where it proves one:

- The `requires` implies `⊥`, so no arguments meet it, and each `ensures` holds for no reason.
- An `ensures` follows from the `requires` for every result of its type, as `result < 256` does for a `u8`.

A warning changes neither the theorem's bytes nor the exit status. With `--diagnostic-format json`, the report has the warnings too. Only a proof gives a warning, so silence doesn't mean that a contract is strong. Parameters and results of `u8` to `u128` count as in range, and other types give no such fact. `main`, constants, closures, async functions, methods of a trait or its impls, and functions with an `impl Trait` in their result aren't asked about. The option needs a whole theorem, so `--trial` refuses it.

### Contracts as data

`rattle contract-list ROOT --crate-name NAME --output FILE` writes a line of JSON for each function, with its place, generics, parameters, result, marks and clauses. It needs no proofs. [The page of the format](CONTRACTS-JSON.md) describes it.

## What is missing

- **Some of the language.** There is no `static mut`, `union`, 128-bit `repr` on an enum, `asm!`, `core::arch` or `include_bytes!`, and no procedural macro (though `macro_rules!` supports [declarative derives](MACROS.md#declarative-derive-macros)), build script or package manager. `GlobalAlloc`, `read_volatile`, `#[link]`, `extern "system"` and statics in `extern` blocks are refused too.
- **A full standard library.** It has most of the usual types, but lacks their rarer methods, and can't start a process. `Vec`, `Box`, and `alloc::collections::VecDeque<T, A>` (`Vec`-backed) take an allocator, whereas `String`, the maps, `std::collections::VecDeque<T>` (ring buffer over `Slots<T>`), `Rc`, and `Arc` use `Global`. `std::os::linux` provides 292 verified Linux syscall wrappers (plus 10 functions in `std::io` wrapping 8 vectored/cmsg syscalls), and `core::operations::{map_pages, unmap_pages, remap_pages}` provide verified anonymous page mapping, while raw `mmap`, `mprotect`, `sigaltstack`, and `io_uring` are not exposed yet.
- **Contracts for most of that library.** It is proved safe, but for a few modules that its READMEs name. Nothing yet says what some iterators yield, or what the collections' rarer methods do. So you can't prove a claim that depends on those.
- **Proofs of foreign code.** A program that calls [a foreign function](../compiler/backend/abi/ffi/README.md#with-a-verdict) takes its contract as an axiom, and no theorem covers its executable. One that foreign code calls needs `proved = False`.
- **Generated proofs for [some safe code](../compiler/proving/proof-terms/README.md#what-is-unsupported).** The compiler names the statement and the reason.
- **Generated proofs that always check.** Some valid functions get "compiler bug: the proof generated .. doesn't check".
- **A build-time check of generic code's types.** One that is too large, nests too deeply or contains itself may compile, and then abort as the program runs, even a proved one. [A future](../tests/language/futures/aborts) can be such a type.
- **Debug information.** Executables name their functions, but have no line or unwind tables. An inlined function loses its name, so a profile or a breakpoint sees only its caller. With `fuel = 0` in its rule, a proved program inlines nothing, and an unproved one nothing in that crate. `rattle build --fuel 0` does that for each crate that it compiles. At O3, [a tool](../tools/frames/README.md) gives a profile the inlined functions' names. At O3, a call just before a return may be a jump, so its caller is gone from the stack too. An endless recursion may then spin, where other levels abort with a stack overflow.
- **Proofs of very large crates in parts.** A crate is proved as a whole, on one machine, and again after each edit. Its largest single check grows about in line with the crate: one of 20,000 generated functions, each a `u8 -> u8` with one branch and two calls, took 9% of [AnTT's step limit](#the-compiler-may-give-up), and 7 GiB of memory. Larger functions take more.
