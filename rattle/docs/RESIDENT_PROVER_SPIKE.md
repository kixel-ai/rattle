# Resident prover spike

This document records the time-boxed `quest/m2/spike-resident-prover-server` experiment. The prototype was deliberately kept out of `rattle/compiler/`. It lived in the ignored `rattle/build/compiler-spike/` tree and was rebuilt with the supplied seeded compiler. That keeps this report from presenting an unproved compiler change as production code.

## What was tested

The scratch binary accepted `rattle prove --graph PATH --threads N --memory-budget BYTES`. Its graph contained the normal Bazel `contracts`, `theorem`, and `typing` actions for `core`, `os`, `access`, `heap`, `global`, and `alloc`, ordered by their two dependency branches. With `--rpc`, JSON Lines requests selected `build`, `prove`, `rebuild`, `contract-list`, and `shutdown`.

The process loaded the checked-logic directory into immutable `Arc`-owned bytes once. It synchronously dropped temporary elaboration and proof-term state at action boundaries. It reused decoded contract and whole interface objects when their path, checksum, offset, and length were unchanged. The cgroup `memory.max` was checked against the requested budget before serving requests. Responses contained `passed`, `trial`, `actions`, and structured diagnostics.

## Results

All measurements ran on `azure-x64`, `x86_64-linux`, with twelve pinned CPUs and a 24 GiB cgroup limit. The cold multi-crate comparison used the six production libraries and compared every output file, including contracts, theorem, typing, layouts, passed-contract slices, and records.

| run | wall time | cgroup peak | result |
| --- | ---: | ---: | --- |
| Bazel, `--nouse_action_cache` | 319.62 s | 12.67 GiB | passed, 54 actions |
| resident full graph | 245.38 s | 11.09 GiB | passed, 18 actions |
| resident repeat 1 | 205.85 s | 11.69 GiB | passed, 18 actions |
| resident repeat 2 | 205.90 s | 11.44 GiB | passed, 18 actions |
| resident repeat 3 | 252.47 s | 11.82 GiB | passed, 18 actions |
| resident repeat 4 | 212.43 s | 11.84 GiB | passed, 18 actions |

The resident outputs matched the corresponding Bazel outputs byte for byte in all six crates. No new axioms were introduced by the scratch run. The resident peak was lower in these trials and the full graph was faster than the no-action-cache Bazel run, while repeat wall time remained variable. The resident run was not a hermetic build because it reused one process and loaded the checked-logic archive once. An earlier alternating baseline used ordinary Bazel action-cache settings and is excluded from the table because it was not a cold comparison.

The warm edit loop reused one process after the graph admission. The selected function was `vec-gap-impl-Gap-T-A-is_empty` in `alloc`.

- Initial Bazel trial was 15.44 seconds and the initial resident trial was 8.89 seconds.
- Six alternating edits measured 2.59–3.25 seconds for the resident request and 2.68–3.01 seconds for the Bazel trial.
- A deliberately false implementation failed in 3.57 seconds in the resident process and in 3.35 seconds through Bazel.
- Restoring the original source passed again in 3.79 seconds in the resident process and 3.37 seconds through Bazel.
- `contract-list` reported 516 `alloc` contracts, 10,188 `core` contracts, 336 `heap` contracts, and 53 `os` contracts after admission.
- `rebuild` completed in the same process and returned the same contract-list counts.

The warm path demonstrates process reuse and clean failure recovery. It does not establish a general per-function eviction policy for every AnTT arena. That needs dedicated instrumentation and memory tests before production adoption.

## Integration design

`snek` can treat the resident driver as an optional proving worker.

1. Generate a graph from the same action arguments that Bazel would use. Keep source paths, checked-logic hashes, feature flags, type-depth limits, axioms, and crate dependency order in the graph.
2. Start one worker in a cgroup whose `memory.max` is no greater than the requested budget. Send JSON Lines requests over stdin and read one response per request.
3. Use `build` for the initial dependency-ordered admission, `prove` with `function` for a selected edit, `contract-list` for agent completion and lookup, and `rebuild` after a graph or checked-logic change.
4. Treat `passed: false` diagnostics as ordinary tool output. Restart the worker on a budget violation, checked-logic change, source graph change, or protocol failure.
5. Keep Bazel as the hermetic CI and release verdict path until a proved implementation has an equivalence harness and a bounded-memory policy.

The wire format should remain JSON Lines with request `id`, `method`, and `params`. The stable response fields are `passed`, `trial`, `actions`, and `diagnostics`. The spike did not add this protocol to the public compiler CLI.

## Follow-up decision

The measured resident peak is promising, but the wall-time result is slower and the warm latency is comparable to the existing trial driver. The scratch implementation also needs a proved ownership model for shared contracts, explicit invalidation for edited interfaces, and a first-class eviction test. No production follow-up issue is filed from this spike. A future implementation quest should be opened only after a maintainer chooses to carry the protocol and commits to the required compiler and downstream proof gates.
