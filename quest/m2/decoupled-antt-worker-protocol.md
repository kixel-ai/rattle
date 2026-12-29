# [M] Measure a decoupled AnTT worker for full proofs

## Goal

Implement and measure a bounded AnTT worker protocol for complete proof requests. Verify source and executable identities before artifact lookup, compare end-to-end proof timings and per-proof transport overhead with the statically linked image, and preserve the existing kernel, cache, bootstrap, and portability invariants.

## Plan

- Define a coarse-grained worker request and response boundary for complete proof invocations.
- Refuse stale or mismatched worker artifacts using source and executable identity checks before any cache lookup.
- Measure library/core, library/std, and affected compiler proof requests through the worker and the static image, including startup, transport, peak RSS, and total wall time.
- Keep the landed bounded dev bootstrap and its transport/identity measurements in the parent spike. This quest covers the remaining full-proof protocol experiment only.

## Related

- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) - landed bounded dev bootstrap and boundary measurements
- [AnTT facade and host isolation](/quest/m2/antt-facade-and-host-isolation.md) - related AnTT boundary work

## Hosts

- linux
- x86_64 - full-proof timing and memory measurements
- macos - portability check for worker packaging when implemented
