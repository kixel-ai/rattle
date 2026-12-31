# [M] Harden antt-facade error handling, tactic capability guards, and host TCB isolation

## Goal

Close silent failure coercions, bypassable name-based tactic restrictions, untyped host-term protocols, and host/plugin TCB isolation gaps between Rattle and AnTT: replace silent `unwrap_or_default`/error-dropping in `rattle/compiler/antt-facade` with fail-closed `Result` APIs, replace bypassable `GuestScope::tactics_refused` with a refiner-enforced `TacticCaps` bitmask, type de Bruijn levels/indices/locations and validate `Packer` eagerly, and close open host/cache isolation rows (`E237`, `C74`, `C112`, `C128`, `E247`, `N4`, and uncached `CheckOptions::kernel`).

Non-goals: decoupling AnTT into an external worker/dylib (spiked in [`/rattle/docs/bootstrap-spike.md`](/rattle/docs/bootstrap-spike.md), owned by [`/quest/m2/decoupled-antt-worker.md`](/quest/m2/decoupled-antt-worker.md)), or duplicating PR `#45` (`C93`/`C104`/`C117`/`C125`), PR `#46` (`N3`), or PR `#48` (`E273`/`E291`/`C116`).

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ harden both sides of the Rattle↔AnTT host boundary (`rattle/compiler/antt-facade` and `antt-elab`/`antt-refiner` host isolation) together so Rattle's prover can no longer silently drop axiom/I/O errors, confuse de Bruijn levels with indices, or bypass snippet tactic restrictions via `simp`/`rw` (rejected: leaving `unwrap_or_default` and `Term::Missing` fail-open paths in `antt-facade`; patching `tactics_refused` with more tactic names instead of capability enforcement in the refiner).

- **Eliminate silent error dropping & empty-bytes coercions in `antt-facade` ([`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L160-L335), [`compute.rs`](/rattle/compiler/antt-facade/src/compute.rs#L9-L36), [`report.rs`](/rattle/compiler/antt-facade/src/report.rs#L27-L77), [`replay/terms.rs`](/rattle/compiler/antt-facade/src/replay/terms.rs#L195-L203), [`project.rs`](/rattle/compiler/antt-facade/src/project.rs#L31-L151), [`check/filed.rs`](/rattle/compiler/antt-facade/src/check/filed.rs#L62-L72), [`interface.rs`](/rattle/compiler/antt-facade/src/interface.rs#L79-L86)):**
  - Stop `check.rs:265-286` from discarding locationless policy errors (including unaccepted-axiom errors emitted at `NO_LOCATION`) whenever any located error exists, or truncating distinct failure classes to 1; collect and report all `project.problems` instead of only `.first()` (`check.rs:160`).
  - Change `Accepted::computed` / `Report::computed` from `Option::unwrap_or_default` (`check.rs:323`) / `&[]`-on-OOB to `Result<Vec<u8>, ComputeError>` so failed constant evaluation or byte overflow cannot silently become `Some []`.
  - Restrict `Term::OrElse` (`replay/terms.rs:197-203`) to fall back strictly on a typed `NotExported` lookup result (failing loudly on syntax, module, or import errors).
  - Return `Result` instead of `unwrap_or_default()` / ignored `_ = read_exact(...)` in `project::add_cache`, `filed::listed_in`, and `interface::Part::move_to`; replace detached `FreedAside::drop` thread spawning (`check.rs:383-390`) and permanent stuck `cache/fault` with caller-managed cleanup and structured fault quarantine.
- **Refiner-enforced `TacticCaps` & strongly typed `antt-facade` terms/handles ([`antt/crates/antt-elab/src/session/entry.rs`](/antt/crates/antt-elab/src/session/entry.rs#L780-L788), [`rattle/compiler/antt-facade/src/replay.rs`](/rattle/compiler/antt-facade/src/replay.rs#L489-L499), [`term.rs`](/rattle/compiler/antt-facade/src/term.rs#L21-L25), [`packer.rs`](/rattle/compiler/antt-facade/src/packer.rs#L111-L235), [`handles.rs`](/rattle/compiler/antt-facade/src/handles.rs#L64-L78), [`module.rs`](/rattle/compiler/antt-facade/src/module.rs#L163-L167)):**
  - Replace name-based `GuestScope::tactics_refused` (which `entry.rs:780-788` notes is bypassed whenever `simp`/`rw`/`first_of` invoke `search`/`cc`/`omega` internally) with a `TacticCaps` capability bitmask (`allow_search`, `allow_data_choice`, `allow_context_scan`) enforced inside `antt-refiner` and `antt-tactics` across nested tactic sub-calls.
  - Replace bare `Term::Local(usize)` / `Term::Innermost(usize)` with distinct newtypes (`LevelIdx(u32)` / `DeBruijnIdx(u32)`), replace magic sentinel `NO_LOCATION: u32 = u32::MAX` with `Option<LocationId>` using checked offset arithmetic (`module.rs:163-167`), validate `Packer` arity eagerly with `Result` (removing `Term::Missing` fallback), and prevent `Fields::push`'s `"unnamed-N"` synthesis from colliding with genuine user fields (`term.rs:362-370`).
  - Require explicit `project.allow_native_extensions(&[...])` in `antt-facade` instead of hardcoding `["nat", "char", "string"]` at `check.rs:649`.
- **Close host & cache TCB isolation rows in `antt-elab`/`antt-refiner` (`E237`, `C74`, `C112`, `C128`, `E247`, `N4`, `CheckOptions`):**
  - **`E237` ([`antt/crates/antt-refiner/src/seal.rs`](/antt/crates/antt-refiner/src/seal.rs#L235-L242), [`seal.rs`](/antt/crates/antt-refiner/src/seal.rs#L437-L441)):** Run `shows_nothing_hidden` on host-built modules too (removing the blanket `self.looks.is_built()` skip, keeping an explicit per-module opt-in only where strictly required) and turn `NoteKind::UnfoldsNothing` on axioms/non-sealed defs into a hard error.
  - **`C74` & `E247`:** Forbid host/plugin modules from declaring module paths under another library's prefix (`C74`), and enforce direct-dependency checks on every path resolution step so `use` cannot expose undeclared libraries (`E247`).
  - **`C112`, `C128`, `N4` & `CheckOptions::kernel` ([`antt/crates/antt-elab/src/session/options.rs`](/antt/crates/antt-elab/src/session/options.rs#L190-L195)):** Hash operator fixities into `.iantt` export digests (`C112`), record cache reads on plugin tactic calls and record field accesses (`C128`), record the active native-extension set (`N4`) and kernel identity (`old`/`new`/`proved`) in `.oantt`/`.iantt` headers, and include `CheckOptions::kernel` in artifact cache validity checks. (Leave display-only function-pointer callbacks `CheckOptions::{heads, folds}` out of cache keys, since function addresses are not stable across PIE/rebuilds and affect only refusal formatting.)
- **Verification & bootstrap:**
  - Add unit/integration tests in `antt-facade` and `antt-elab` covering: unaccepted-axiom error preserved beside a located error, `bytes_of` failure returning `Err`, `Term::OrElse` failing on malformed name, `simp`/`rw` unable to invoke `search` when `TacticCaps` disallows it, `E237`/`C74`/`C112`/`C128`/`E247`/`N4`, and kernel-mismatch cache rejection.
  - Update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md).
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`), rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (byte-identical stages 4 and 5 on `x86_64-linux`), and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - open PR `#45`
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - open PR `#48`
- [Spike decoupled AnTT worker and fast 2-stage dev bootstrap](/rattle/docs/bootstrap-spike.md) - compares the worker and library boundaries

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
- macos - verifies `bootstrap-static` (`antt-facade` static archive & tests) portability
