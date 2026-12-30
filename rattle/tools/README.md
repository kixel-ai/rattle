# Rattle tools

Run the Bazel commands from `rattle/` on x86-64 Linux.

## Format Rattle files

```sh
bazel build //tools/format/cli:rattle_format.proved
fmt=bazel-bin/tools/format/cli/rattle_format.proved
"$fmt" --check src/main.rt src/lib.rt
"$fmt" --stdout src/main.rt
"$fmt" -- --example.rt
```

Without a mode, the formatter rewrites changed files in place. `--check` leaves
every file untouched, lists each file that needs formatting on stderr and exits
with failure if any differ. `--stdout` takes exactly one file and prints its
formatted text even if it was already clean. Use `--` before names starting
with a dash. Read, syntax, formatting and write errors also fail the command.

The [formatter's proof](format/README.md) covers the relationship between
input and returned source. CLI tests cover file handling, diagnostics and exit
status. For the fast development build, use `//tools/format/cli:rattle_format`.

## Check stack use and trace a run

`bazel test //compiler/cli/tests/recursion/...` checks the baseline stack of
both compiler CLIs, the formatter, the tracer and the stack checker itself.
[Stack depth](stack-depth/README.md) explains how to review the cycle bounds
and why optimized frames may differ.

Build `//tools/tracer` and follow the [tracer walkthrough](tracer/README.md)
to instrument a copy of an executable. Use [compiler.txt](tracer/probes/compiler.txt)
for compiler phases and queries or [heap.txt](tracer/probes/heap.txt) for
allocations. The original program's verdict does not cover the instrumented copy.

## Tidy and audit AnTT

From the repository root, run `ANTT=/path/to/antt python3 antt/tools/tidy/tidy.py --root antt FILE.antt ...`.
[Tidy](../../antt/tools/tidy/tidy.py) edits files in place and checks their
kernel terms. Include a module's children, since it only rechecks named files.

The Linux `antt-tests` gate runs the [recursion audit](../../antt/tools/recursion-audit/README.md).
It needs Python 3 and a Rust v0 demangler. The audit also looks beside the
resolved `cc` executable for GNU `c++filt`.

For a deeper check, run one of these commands from the repository root.
Paths are relative to `antt/` and default to `lib`. Each uses one build job,
one checker thread and no AnTT cache.

```sh
just audit-comparisons lib/native
just audit-read-back lib/native
just recheck lib/native
```

The first asks the kernel to check the refiner's closed comparisons. The second
evaluates terms after read-back and checks that their values agree. On Linux,
[recheck](../../antt/tools/cfg/recheck.toml) asks the proved kernel for a
second opinion. Use a project directory such as `lib/native` to see the
`KERNELS` agreement count. A single-file check omits this summary.
