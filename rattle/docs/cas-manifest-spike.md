# Immutable proof cache spike

**Keep the current interface format.** On the seven standard library crates, dropping
action-local caches and compressing whole outputs captured 99.1% of the allocated space
saved by the content-addressed store (CAS). Splitting and sharing modules saved another
60.9 MiB. Reconstructing the current format on each warm typing pass took a median
6.19 seconds. These results favor incremental compression over a format migration.

## What ran

The [offline adapter](https://github.com/kixel-ai/rattle/blob/916298aa34c0827bb70ced38b089d59d80ebb689/tools/cas_manifest.py) consumes trusted outputs of a
successful build. It leaves the kernel, compiler, cache hit rules and wire formats alone.
The [benchmark](https://github.com/kixel-ai/rattle/blob/916298aa34c0827bb70ced38b089d59d80ebb689/tools/cas_manifest_bench.py) ran on a shared x86-64 Linux host
with Python 3.14.10. The supplied compiler rejected the branch's different
`RattleSwapping` logic, so both arms used the compiler's
[matching source snapshot](https://github.com/kixel-ai/rattle/commit/34a4a793413422210fc59604ce146b0e7a23b843).
The benchmark used that matching compiler and source snapshot for both arms.
The Bazel build took 252.78 s with 8,958,012 KiB peak RSS as reported by GNU time.
It ran all seven targets with release proof reuse disabled.

The prototype and tests are archived at the measured revision. They parse only
format 98 and the sliced library interface layout. To reproduce, start at the
repository root with the two commits available locally and a compiler built for
the matching source snapshot at `rattle/build/rattle`. The commands extract both
revisions into a fresh directory. Use only a trusted execution log, since the
harness replays its arguments and environment.

```bash
set -euo pipefail
tmp=$(mktemp -d)
git archive 34a4a793413422210fc59604ce146b0e7a23b843 antt rattle x86-model | tar -x -C "$tmp"
git archive 916298aa34c0827bb70ced38b089d59d80ebb689 tools tests | tar -x -C "$tmp"
mkdir -p "$tmp/rattle/build"
cp rattle/build/rattle "$tmp/rattle/build/rattle"
(
  cd "$tmp/rattle"
  quest gate bazel --batch build --define checked=off --jobs=8 \
    --local_resources=cpu=8 --local_resources=memory=24576 \
    --execution_log_json_file="$tmp/actions" \
    //library/core //library/os //library/access //library/heap \
    //library/global //library/alloc //library/std
)
quest gate python3 -B "$tmp/tools/cas_manifest_bench.py" "$tmp/rattle/bazel-bin" "$tmp/actions" "$tmp/run"
(cd "$tmp" && python3 -B -m unittest -v tests/cas_manifest_test.py)
```

## Retained disk

The original 21 `.contracts`, `.theorem` and `.typing` files contained 2,836,572,153
bytes. All seven crates use [sliced typing](../compiler/cli/rattle/src/proofs.rt).
Each `.typing` is already a seven-byte `passed\n` marker. This sample cannot measure
the duplicate theorem copy in unsliced crates. The 4,669 action-local `.oantt` files
added 4,211,172,738 bytes. All rows retain the same 21 `.below`, `.layouts` and
`.records` sidecars (2,754,652 bytes). Allocated space sums regular file blocks
(`st_blocks * 512`). It excludes directory metadata, unrelated Bazel products and
temporary reconstruction space.

| Retained files | Logical bytes | Allocated MiB |
| --- | ---: | ---: |
| Original including action caches | 7,050,499,543 | 6,733.19 |
| Original without action caches | 2,839,326,805 | 2,707.88 |
| Independent zstd level 3 frames plus sidecars | 350,435,533 | 334.28 |
| Live CAS objects, roots and sidecars | 277,514,206 | 273.40 |
| Live CAS plus standalone module blobs and sidecars | 1,409,069,175 | 1,370.65 |

The live store packed 3,490 parts with 2,139 distinct kernel-item payloads into
4,423 objects and one root list (274,759,554 bytes before sidecars). Independent
compression of the same 21 files used 347,680,881 bytes. A single pack took 16.71 s
and peaked at 421 MiB RSS. After the trials, importing all 4,669 standalone modules
and verifying their cores took 34.49 s. This grew the store to 13,438 objects
(1,406,314,011 bytes before roots and sidecars). That row counts the extra core and
envelope blobs only. It has no index for replaying those scratch files.

The alternatives describe retained storage if the original files are discarded.
The benchmark keeps originals and stages another complete live set for the checker.
It measures neither peak checkout space nor the full compiler graph. A checkout below
10 GiB remains unverified.

## Deserialization and typing

Every reconstructed stage matched the original SHA-256. The harness ran five paired
trials, reversing order each time. Each pass invoked the same seven `rattle typing
--sliced` commands sequentially with 12 threads per invocation. Cold starts with an
empty output directory. Warm repeats with the preceding pass's AnTT cache. Both use
fresh processes, with no OS page cache flush. CAS verifies and reconstructs all 21
stage files before each pass. Both arms use the original layout sidecars. All 140
invocations succeeded with the expected marker and the manifests contained no axioms.

Values are medians with observed ranges. Checker RSS is the largest individual child
peak per pass. Driver RSS is measured separately. Neither is a simultaneous process
tree total.

| Input and cache state | Wall s | Checker peak MiB | Driver peak MiB |
| --- | ---: | ---: | ---: |
| Original cold | 27.23 (25.36–32.74) | 2,768 (2,747–2,776) | 83 (83–83) |
| CAS cold | 31.89 (27.11–38.77) | 2,773 (2,754–2,792) | 181 (180–181) |
| Original warm | 10.86 (8.56–13.39) | 815 (810–826) | 83 (83–83) |
| CAS warm | 17.38 (16.16–22.17) | 830 (807–835) | 181 (180–181) |

Cold wall times and checker RSS ranges overlap. CAS reconstruction alone took 6.26 s
(5.90–6.97) cold and 6.19 s (5.85–6.29) warm, or 20% and 36% of their respective
median pass times. The warm penalty is visible even with the checker cache populated.
These trials exercise real typing after a proof build. They do not compare full
theorem proving, native CAS reads or direct-zstd read latency.

## What the prototype enforces

- **C93 and C125.** A reference pins a full lowercase SHA-256 of raw bytes and their
  length. Writers close a same-directory temporary zstd frame and publish via
  `link(2)` without replacing an existing name. Losers verify the winner. Reads open
  a regular file without following a final symlink, bound input and output by the
  pinned length, require one complete frame and rehash its bytes. Eight writers
  racing at publication converged. Truncated addresses, overwritten or concatenated
  frames, stale nonempty directories and symlinks failed closed. No reader depends on
  moving stale files out of the way. Crash durability was outside this test.
- **C104.** Each canonical JSON stage node names the manifests of its input stages
  from the Bazel action. The adapter collects digests of format-98 `rests-on` pairs.
  A bottom-up walk recomputes the union of these and every child's axioms and checks
  the entire canonical node. The [tests](https://github.com/kixel-ai/rattle/blob/916298aa34c0827bb70ced38b089d59d80ebb689/tests/cas_manifest_test.py) exercise
  a diamond with a pass-through axiom, a forged omission and a missing leaf.
  This works only for complete edges and accurate producer declarations. A digest
  cannot detect an axiom omitted by the producer before the root was pinned.
- **Reporting.** Both standalone and embedded [AnTT modules](../../antt/crates/antt-elab/src/artifact.rs)
  go through the same seal and body checks. The adapter splits encoded kernel items
  from the header, directory, shows and read trace. A stage's experimental semantic
  digest covers its name, compiler and logic hashes, named cores, child semantic
  digests and axiom union. An explicit query renders a core summary without opening
  the envelope. The reconstruction manifest pins both pieces and the exact
  [interface framing](../compiler/antt-facade/src/interface.rs). Real diagnostics
  still use today's reader and all its read checks.

The store assumes a trusted directory, successful producer and externally pinned
roots. It cannot authenticate arbitrary artifacts, validate the producer's dependency
discovery or replace kernel admission. The current soundness work in
[#45](https://github.com/kixel-ai/rattle/pull/45) and
[#49](https://github.com/kixel-ai/rattle/pull/49) remains necessary.

## Migration decision

1. Keep scratch-cache elision in [#60](https://github.com/kixel-ai/rattle/pull/60)
   independent. For persistent storage, first try compressing the existing files at
   the archive boundary. Preserve the current random-access reader and integrity
   checks. Measure restore latency and unsliced compiler crates before changing live
   storage.
2. Per-function verdicts **do not follow automatically**. A synthetic function node
   invalidates its caller and leaves an unrelated function untouched. The real unit
   here is a module. Safe function reuse still needs canonical MIR, target and limits,
   own and callee contracts, type layouts and invariants, static values and hand-proof
   dependencies. The experimental digest must never authorize a cache hit.
3. Revisit a shared format only with a native reader that avoids full reconstruction,
   complete producer-side dependency tracking and evidence on the compiler graph.
   Compare cold and edited runs against cache-free verdicts, axiom sets and refusals,
   exercise the corruption cases and run the standard library and compiler proof
   gates before enabling reuse.
