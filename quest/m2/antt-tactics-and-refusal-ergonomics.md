# [M] Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP

## Goal

Improve day-to-day proof automation and agent/editor feedback loops across AnTT without changing `antt-core` or `antt-native`: port community `grind`/`omega`/`cc` tactic upgrades and concise refusal diagnostics, add missing `native.List`/`Quot`/`SetTrunc`/`Path` library lemmas, enforce `--process-memory` and `libantt_facade.dylib` build IDs on macOS, and land the verified `antt-lsp` and `tree-sitter` fixes.

Non-goals: altering AnTT's core type theory or `antt-native`, adding a separate Rattle-language LSP server crate, or weakening tactic soundness.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ split AnTT-side tactic, refusal, macOS-host, and LSP ergonomics into their own `m2` quest so they iterate cleanly and independently of Rattle CLI/compiler changes.

- **Tactic upgrades ([`antt/crates/antt-tactics/src/`](/antt/crates/antt-tactics/src/)):**
  - Port [`anthropics/rattle#1627`](https://github.com/anthropics/rattle/pull/1627) and [`#255`](https://github.com/anthropics/rattle/pull/255) (`@mwquantified`): `grind` power monotonicity, affine E-matching on listed lemmas, native `Nat.compare` reading in `omega`, and `grind` extensionality/denial/quotient/`native.Int` linear fixes.
  - Port [`#1607`](https://github.com/anthropics/rattle/pull/1607) (do not cache an `omega` lemma match cut short by an expired clock), [`#1622`](https://github.com/anthropics/rattle/pull/1622) (retry `cc` pair comparisons at the larger last-try step budget), and [`#1756`](https://github.com/anthropics/rattle/issues/1756) (`omega` evaluating numeral division by 0).
  - Port `@alokr-dhub`'s `grind` fixes ([`#189`](https://github.com/anthropics/rattle/pull/189), [`#190`](https://github.com/anthropics/rattle/pull/190), [`#200`](https://github.com/anthropics/rattle/pull/200), [`#201`](https://github.com/anthropics/rattle/pull/201), [`#216`](https://github.com/anthropics/rattle/pull/216), [`#217`](https://github.com/anthropics/rattle/pull/217)): record witnesses field-by-field, char/text literal discrimination, constant-function witnesses, and showing deciding fields before composite subterms in refusals.
- **Readable refusals & AnTT stdlib lemmas (`antt/crates/antt-{elab,tactics}/`, `antt/lib/`):**
  - Port [`petr-bauch/rattle`](https://github.com/petr-bauch/rattle) ([`anthropics/rattle#1614`](https://github.com/anthropics/rattle/pull/1614) & `compiler-improvements`): opener span in bracket errors, clipping giant record types in field errors, naming untaken hypotheses inline at a `grind` bound, concise refusal output (`ANTT_CONCISE_GOALS`), and `native.List` `get_elem?` take/drop lemmas.
  - Port general AnTT library lemmas: `native.List` (`sum`, `sum_by`, `count_by`, `all`, `any`, `max_of` — [`#251`](https://github.com/anthropics/rattle/pull/251)), `Quot.Lemmas.rec₂` ([`#196`](https://github.com/anthropics/rattle/pull/196)), two-argument dependent `SetTrunc` eliminators ([`#179`](https://github.com/anthropics/rattle/pull/179)), and `Path` groupoid/action lemmas (`sym-sym`, `ap-∙`, `sym-∙` — [`#178`](https://github.com/anthropics/rattle/pull/178)).
  - Fix [`#1801`](https://github.com/anthropics/rattle/issues/1801) (show the answered goal when a hand proof in `proofs/` stops elaborating) and [`#1701`](https://github.com/anthropics/rattle/issues/1701) (`antt-meter` `--process-memory` silently ignored with many supplementary groups).
- **macOS host parity & `antt-lsp` / `tree-sitter` fixes ([`antt/crates/antt-meter/src/`](/antt/crates/antt-meter/src/), [`antt/crates/antt-lsp/src/`](/antt/crates/antt-lsp/src/), [`antt/editors/tree-sitter/`](/antt/editors/tree-sitter/)):**
  - Enforce `--process-memory` on macOS ([`anthropics/rattle#317`](https://github.com/anthropics/rattle/pull/317), `xymoxy/rattle`) and include `libantt_facade.dylib`'s `LC_UUID` in the macOS cache build ID (extending PR `#9`; supports `rattle2/quest/m19/macos-arm64-proving.md`).
  - Land `antt-lsp` perf/correctness fixes: cached `LineStarts` + UTF-16 checkpoints ([`anthropics/rattle#242`](https://github.com/anthropics/rattle/pull/242)), CR/CRLF positions ([`anthropics/rattle#45`](https://github.com/anthropics/rattle/pull/45)), `..` URI normalization ([`anthropics/rattle#111`](https://github.com/anthropics/rattle/pull/111)), `file://localhost/` ([`anthropics/rattle#79`](https://github.com/anthropics/rattle/pull/79)), header line bounds & duplicate `Content-Length` ([`anthropics/rattle#104`](https://github.com/anthropics/rattle/pull/104)), clamped 32-bit positions ([`anthropics/rattle#109`](https://github.com/anthropics/rattle/pull/109)), plaintext hover format negotiation ([`anthropics/rattle#1028`](https://github.com/anthropics/rattle/pull/1028)), tuple/action parenthesis hover ([`anthropics/rattle#1156`](https://github.com/anthropics/rattle/pull/1156)), shared import check across open docs (`openrattleorg/rattle#832`), and `tree-sitter` `pub instances` parsing ([`anthropics/rattle#204`](https://github.com/anthropics/rattle/pull/204)).
- **Provenance & verification:**
  - Record Apache-2.0 provenance for every ported patch.
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`) on Linux and `bootstrap-static` + macOS `--process-memory` / `LC_UUID` tests on `aarch64-darwin`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (byte-identical stages 4 and 5 on `x86_64-linux`) and confirm `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero regressions (noting any existing hand-proof adjustments if stricter `grind` behavior changes goal output).

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and runs full AnTT and compiler proof suites
- macos - verifies macOS `--process-memory`, `libantt_facade.dylib` `LC_UUID`, and `bootstrap-static`
