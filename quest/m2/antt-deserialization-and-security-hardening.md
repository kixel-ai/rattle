# [M] Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox

## Goal

Eliminate wire/interface integer-truncation and malformed-payload bugs across AnTT (`P0-04`), clear open `serde_json` RUSTSEC advisories in [`antt/Cargo.lock`](/antt/Cargo.lock), block arbitrary file exfiltration through symlinked modules in `antt check`/`report`, tighten CLI overwrite and build-id integrity checks, and fix the `x86-run` sandbox and concurrency bugs—all backed by regression tests and full re-proving.

Non-goals: rewriting AnTT's wire format incompatibly or modifying the formal x86-64/Linux syscall semantics beyond bugfixes matching real Linux behavior.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ bundle wire/deserialization hardening, CVE clearance, symlink/CLI safety, and `x86-run` confinement fixes into a focused `m2` security quest.

- **AnTT deserialization & overflow hardening (`antt/crates/antt-{bytes,text,tree,values,formats,core,elab}/`, `antt/kernels/proved/`):**
  - Reject LEB128 numbers exceeding `u64`/`u128` bit width instead of shifting/wrapping across `antt-bytes`, `antt-text`, `antt-values`, `antt-proved` (`books.rs`), and `antt-elab` ([`anthropics/rattle#1446`](https://github.com/anthropics/rattle/issues/1446), [`#1462`](https://github.com/anthropics/rattle/pull/1462), `rattlex-org/rattlex` `P0-04`).
  - In `antt-formats`, reject interface JSON numbers past `u32::MAX` and level counts past 24 bits (`marks_of`), reject duplicate singleton header lines and duplicate module entries, and include sealed rows in `items_named` ([`#1451`](https://github.com/anthropics/rattle/issues/1451), [`#1452`](https://github.com/anthropics/rattle/issues/1452), [`#1534`](https://github.com/anthropics/rattle/pull/1534), [`#1560`](https://github.com/anthropics/rattle/pull/1560), [`#303`](https://github.com/anthropics/rattle/pull/303), [`#307`](https://github.com/anthropics/rattle/pull/307)).
  - Keep shared wire values alive while writing in `antt-text` so freed temporaries cannot alias subsequent addresses ([`#1460`](https://github.com/anthropics/rattle/pull/1460)); reject non-0/1 bool bytes in `antt-tree` ([`#1623`](https://github.com/anthropics/rattle/pull/1623)) and invalid/multi-char payloads in `antt-values` ([`#1631`](https://github.com/anthropics/rattle/pull/1631)); refuse grammar count overflow in `antt-proved` ([`#174`](https://github.com/anthropics/rattle/pull/174)); accept GNU `ar` symbol table members (`/`, `/SYM64/`) in `antt-core` ([`#1455`](https://github.com/anthropics/rattle/issues/1455)); reject leading `+` in `antt-core` size options and make `antt-bytes::encode_reads` order-independent ([`#304`](https://github.com/anthropics/rattle/pull/304)).
- **Dependency CVEs, symlink exfiltration & CLI/build-id hygiene:**
  - Update `serde_json` in [`antt/Cargo.lock`](/antt/Cargo.lock) from `1.0.151` to `>=1.0.157` (clearing `RUSTSEC-2026-0649`, `0650`, `0659` per [`anthropics/rattle#153`](https://github.com/anthropics/rattle/pull/153)).
  - Do not quote source text from files reached via symlinks in `antt check`/`report` parse refusals ([`anthropics/rattle#1540`](https://github.com/anthropics/rattle/pull/1540) / `openrattleorg/rattle#243`), and escape control characters in project/mount error diagnostics ([`anthropics/rattle#241`](https://github.com/anthropics/rattle/pull/241)).
  - Harden `rattle` CLI overwrite protection across `--spec`/`--antt`/`--logic`/`--checked-logic`/`--axiom` and derived `.axioms`/`.partial` outputs ([`anthropics/rattle#115`](https://github.com/anthropics/rattle/pull/115), [`anthropics/rattle#150`](https://github.com/anthropics/rattle/issues/150)), make `antt interface` refuse overwriting non-interface files ([`anthropics/rattle#210`](https://github.com/anthropics/rattle/pull/210)), and fix `rattle` executable build-id hashing where `FoldHasher` could forget prior bytes (`rattle-foundation/rattle#496`).
- **`x86-run` confinement & concurrency fixes ([`x86-model/x86-run/confine.c`](/x86-model/x86-run/confine.c), [`x86-model/x86-run/host.c`](/x86-model/x86-run/host.c), [`x86-model/x86-run/timers.c`](/x86-model/x86-run/timers.c)):**
  - Bar `TIOCSTI` on terminals ([`#274`](https://github.com/anthropics/rattle/pull/274)), reject guest-forged `AIMED` `siginfo` codes ([`#301`](https://github.com/anthropics/rattle/pull/301)), validate `cmsghdr` bounds directly in `stays()` ([`#364`](https://github.com/anthropics/rattle/pull/364)), guard `iovec` with `UIO_MAXIOV` ([`#346`](https://github.com/anthropics/rattle/pull/346)), make `shared->signal` atomic and reset forked/dead timers ([`#102`](https://github.com/anthropics/rattle/pull/102), [`#184`](https://github.com/anthropics/rattle/pull/184)), and allow zero-length addresses in offline `sendto`/`sendmsg` ([`#183`](https://github.com/anthropics/rattle/pull/183)).
- **Provenance & verification:**
  - Record Apache-2.0 provenance in commit messages for all ported patches.
  - Add unit/integration tests for each deserialization, symlink, CLI, and `x86-run` fix; run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and verify `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` soundness quest
- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](https://github.com/kixel-ai/rattle/pull/45) - sibling `m2` cache soundness quest

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle`, verifies `x86-run` confinement tests, and runs `//compiler:proved` and `//compiler:verdicts`
