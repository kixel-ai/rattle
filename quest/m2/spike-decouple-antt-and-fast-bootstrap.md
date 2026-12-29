# [M] Measure a decoupled AnTT worker for full proofs

## Goal

Measure the time to rebuild a standalone AnTT worker after a one-line edit to `antt/crates/antt-elab` and re-prove `//library/core`. Report whether the rebuild meets the [original two-minute target](https://github.com/kixel-ai/rattle/blob/427302320e471b5f772bc5e6b6af6d8e085240e8/quest/m2/spike-decouple-antt-and-fast-bootstrap.md) and how much overhead the worker adds per proof step against the static PGO image.

## Plan

- Follow the [maintainer decision on PR #81](https://github.com/kixel-ai/rattle/pull/81#issuecomment-8190291847). The bounded `--dev` bootstrap and transport and identity probes are complete. Run whole proofs through the worker in this follow-up.
- Prototype one request per project over a pipe. Keep handles and callbacks in the worker. Bound decoding and allocation by the declared project inputs and proof resources. Fail on malformed, truncated or oversized messages and worker errors.
- Check trusted source and executable identities before any artifact lookup, bind both to the cache identity and test stale and mismatched workers against a warm cache.
- Use identical inputs, cache state and host resources for `//library/core` and `//library/std`. Verify matching proof verdicts. Record rebuild, startup, transport, proof-step and total wall times, peak memory and the combined edit-to-core-proof time.
- Document effects on the FFI axioms, trusted code and native worker identity on Linux and Darwin. Preserve the kernel, overflow checks, reference bootstrap, five-stage landing gate and portable static build.

## Related

- [Fast compiler rebuilds and the AnTT boundary](/rattle/docs/bootstrap-spike.md) - static timings and the limits of the transport probe
- [AnTT facade and host isolation](/quest/m2/antt-facade-and-host-isolation.md) - related AnTT boundary work

## Hosts

- linux
- x86_64 - full-proof timing and memory measurements
- macos - portability check for worker packaging when implemented
