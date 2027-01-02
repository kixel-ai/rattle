ci:
    quest gate --timeout 15m -- quest test --tier gate --tag merge --no-phases

# Cross-check the refiner's comparisons against the kernel.
audit-comparisons path="lib": (_audit "audit-comparisons" path)

# Evaluate read-back terms again and check their values.
audit-read-back path="lib": (_audit "audit-read-back" path)

# Ask the proved kernel to check each judgment again (Linux only).
recheck path="lib": (_audit "recheck" path)

# One build job and one checker thread, even on the smallest devloop lane.
# Ambient rustflags would override the selected config. Never reuse checked terms.
[working-directory: 'antt']
_audit config path:
    quest gate env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS cargo run -j 1 --release -p antt --config tools/cfg/{{config}}.toml -- check --no-cache -j 1 {{quote(path)}}
