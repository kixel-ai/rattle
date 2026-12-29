# Development bootstrap loop

`bootstrap.sh --dev` builds an unproved compiler for local iteration. The normal
`bootstrap.sh` command keeps the five-stage landing build, including the
byte-for-byte stage 4 and stage 5 comparison.

## Use

With an existing compatible compiler at `build/rattle`, run this from the
`rattle/` directory.

```sh
./bootstrap.sh --dev
```

The result is `build/rattle-dev`. An explicit output and seed are also
supported.

```sh
./bootstrap.sh --dev build/rattle-dev build/rattle
```

Passing one path treats it as the seed and keeps the default output. The
two-path form can choose a separate output and seed. Replacing a seed is
possible by passing the same path twice, after every generated output has been
checked. The seed is trusted input and the resulting compiler is explicitly
unproved.

The driver generates AnTT and mount sources, compiles the compiler crates in
dependency order with a compatible seed, and stores complete interface,
codegen-interface, and object triples in `build/dev-cache`. A cache key covers
the seed, driver scripts, crate sources, and transitive crate keys. Cache files
are required to be plain files and are hashed before reuse. The final image is
built without LTO or PGO and with Cargo incremental compilation enabled. The
compiler is installed with an atomic rename after its AnTT source stamp has
been checked.

## Measurements

Measurements were taken on `azure-x64` on 2026-12-28 with eight pinned CPUs.
Peak RSS is the cgroup high-water mark.

| Change | Wall time | Peak RSS | Result |
| --- | ---: | ---: | --- |
| First dev build, 209 compiler crates | 542 s | 6.15 GiB | Completed |
| Warm no-change dev build | 14 s | 1.00 GiB | Completed |
| Five one-line compiler edits | 11–16 s each | 1.03–1.65 GiB | All completed |
| One-line `antt-elab` edit | 825 s | 6.65 GiB | Completed, target missed |
| `//library/core` reprove after the AnTT edit | 631 s | 11.13 GiB | Completed |
| `//library/core` reprove after one-line compiler edit | 850 s | 12.13 GiB | Completed |
| Seeded full bootstrap through stage 2 | 1,794 s | 6.73 GiB | Partial baseline, stopped before stages 3–5 |

The compiler edit path meets the everyday iteration goal after its first build.
The AnTT edit still rebuilds the statically linked AnTT image, so it does not
meet the two-minute target. A subsequent `//library/core` reprove completed in
631 seconds with 11.13 GiB peak RSS. The worker and library timings below are
coarse facade checks, so they do not replace this full proof measurement.

A throwaway boundary probe also checked 975 `core` and 533 `std` AnTT files six
times through a child worker and a loaded library. Median check times were
729 ms for the worker and 737 ms for the library on `core`, and 725 ms for the
worker and 692 ms for the library on `std`. These are coarse facade checks, not
full proof runs, so they only establish that the boundary overhead was small in
this probe.

## AnTT boundary decision

The current static image has a broad typed facade with 142 `extern "Rust"`
functions. AnTT artifact identity already combines its source stamp with the
linker build ID, and the static bootstrap fixture exports the kernel identity
and a facade check. Those checks provide the required stale-artifact boundary
for a future worker or versioned dynamic library.

This spike does not land a worker or dynamic library. The measured static-image
rebuild misses the target. The probe found that `kernel_build()` in a loaded
library reports the host executable's linker ID, rather than the shared
library's own ID. A dynamic design therefore needs an explicit library build ID
in its exported identity, while a worker naturally gets its own executable ID.
A follow-up should define a coarse serialized worker protocol or a versioned
`libantt` ABI, reject mismatched source and linker identities before serving
requests, and measure full proof-step overhead against the current image.

## Trust and portability

The dev compiler is explicitly unproved and is suitable for local iteration
only. It does not replace `rattle/reference/`, `bootstrap/proof/`, the static
checks, or the full proof gates. Normal landing still requires the existing
five-stage bootstrap and `stage4 == stage5` on x86-64 Linux.

The driver only changes the development path. It uses the existing shell
compiler interface and keeps `overflow-checks = true` in AnTT Cargo profiles.
The output image remains x86-64 Linux, matching the existing bootstrap backend.
The static AnTT build and its checks remain the portability path for x86-64
Linux, aarch64 Linux, and aarch64 Darwin. A future worker or dynamic library
must use those existing static-build rules and identity checks on each target.
