# Resident prover spike

This document records the time-boxed `quest/m2/spike-resident-prover-server` experiment. The prototype was deliberately kept out of `rattle/compiler/`. It lived in the ignored `rattle/build/compiler-spike/` tree and was rebuilt with the supplied seeded compiler. That keeps this report from presenting an unproved compiler change as production code.

## What was tested

The scratch binary accepted `rattle prove --graph PATH --threads N --memory-budget BYTES`. Its graph contained the normal Bazel `contracts`, `theorem`, and `typing` actions for `core`, `os`, `access`, `heap`, `global`, and `alloc`, ordered by their two dependency branches. With `--rpc`, JSON Lines requests selected `build`, `prove`, `rebuild`, `contract-list`, and `shutdown`.

The process loaded the checked-logic directory into immutable `Arc`-owned bytes once. It synchronously dropped temporary elaboration and proof-term state at action boundaries. It reused decoded contract and whole interface objects when their path, checksum, offset, and length were unchanged. The cgroup `memory.max` was checked against the requested budget before serving requests. Responses contained `passed`, `trial`, `actions`, and structured diagnostics.

## Results

All measurements ran on `azure-x64`, `x86_64-linux`, with twelve pinned CPUs and a 24 GiB cgroup limit. Peak values below use decimal GB because they are raw cgroup byte counts. The cold multi-crate comparison used the six production libraries and compared every output file, including contracts, theorem, typing, layouts, passed-contract slices, and records.

| paired run | Bazel wall / peak (GB) | resident wall / peak (GB) | result |
| --- | ---: | ---: | --- |
| 1 | 163.86 s / 12.75 GiB | 205.85 s / 11.69 GiB | both passed |
| 2 | 184.20 s / 12.83 GiB | 205.90 s / 11.44 GiB | both passed |
| 3 | 199.87 s / 12.76 GiB | 252.47 s / 11.82 GiB | both passed |
| 4 | 169.49 s / 12.63 GiB | 270.42 s / 11.81 GiB | both passed |
| 5 | 195.31 s / 12.00 GiB | 282.22 s / 11.90 GiB | both passed |

Other completed resident runs were 245.38 s / 11.90 GB, 212.43 s / 11.84 GB, 216.47 s / 11.74 GB, and 275.11 s / 11.75 GB. A separate no-action-cache Bazel build took 319.62 seconds and peaked at 12.67 GB, but it ran 54 actions including bodies, interfaces, checked logic, and test theorems. That row is not an equal-work comparison and is recorded only as setup context.

The resident outputs matched the corresponding Bazel outputs byte for byte in all six crates. On equal work, the resident process used less peak memory but was 12–60% slower in these five paired runs. The resident run was not a hermetic build because it reused one process and loaded the checked-logic archive once.

The warm edit loop reused one process after the graph admission. The selected function was `vec-gap-impl-Gap-T-A-is_empty` in `alloc`.

- Initial Bazel trial was 15.44 seconds and the initial resident trial was 8.89 seconds.
- Six alternating edits measured 2.59–3.25 seconds for the resident request and 2.68–3.01 seconds for the Bazel trial.
- A deliberately false implementation failed in 3.57 seconds in the resident process and in 3.35 seconds through Bazel.
- Restoring the original source passed again in 3.79 seconds in the resident process and 3.37 seconds through Bazel.
- `contract-list` reported 516 `alloc` contracts, 10,188 `core` contracts, 336 `heap` contracts, and 53 `os` contracts after admission.
- `rebuild` completed in the same process and returned the same contract-list counts.

The warm path demonstrates process reuse and clean failure recovery. It does not establish a general per-function eviction policy for every AnTT arena. That needs dedicated instrumentation and memory tests before production adoption.

### Not tested

- Independent per-function arena eviction after kernel admission. The prototype drops whole-action state synchronously, but does not instrument or prove eviction at function granularity.
- Full multi-crate verdict and axiom equivalence. The contracts, theorem, typing, layouts, passed-contract, and records outputs matched. A temporary standalone `resident_probe` verdict comparison did build and matched the cold verdict byte for byte, but that single-crate probe does not establish equivalence for the six-crate graph or its axiom set.

## Integration design

`snek` can treat the resident driver as an optional proving worker.

1. Generate a graph from the same action arguments that Bazel would use. Keep source paths, checked-logic hashes, feature flags, type-depth limits, axioms, and crate dependency order in the graph.
2. Start one worker in a cgroup whose `memory.max` is no greater than the requested budget. Send JSON Lines requests over stdin and read one response per request.
3. Use `build` for the initial dependency-ordered admission, `prove` with `function` for a selected edit, `contract-list` for agent completion and lookup, and `rebuild` only for source edits to the graph’s final crate. Regenerate the process for graph or checked-logic changes.
4. Treat `passed: false` diagnostics as ordinary tool output. Restart the worker on a budget violation, checked-logic change, source graph change, or protocol failure.
5. Keep Bazel as the hermetic CI and release verdict path until a proved implementation has an equivalence harness and a bounded-memory policy.

The wire format should remain JSON Lines with request `id`, `method`, and `params`. The stable response fields are `passed`, `trial`, `actions`, and `diagnostics`. The spike did not add this protocol to the public compiler CLI.

## Follow-up decision

The measured resident peak is promising, but the equal-work wall-time result is slower and the warm latency is comparable to the existing trial driver. The scratch implementation also needs a proved ownership model for shared contracts, explicit invalidation for edited interfaces, and a first-class eviction test. No production follow-up issue is filed from this spike. A future implementation quest should be opened only after a maintainer chooses to carry the protocol and commits to the required compiler and downstream proof gates.
