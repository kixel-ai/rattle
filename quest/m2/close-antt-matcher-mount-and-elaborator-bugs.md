# [S] Close AnTT mount symlink (E289) and open elaborator/matcher bugs (R74, R129, R73, C127)

## Goal

Close five untracked open bugs in `antt/docs/soundness-record.md` across `antt/crates/antt-{elab,tactics,matches,values}/`: lexical `..` traversal across symlinks in `antt-project.json` mounts (`E289`), stale negative matcher cache hits (`R74`), pattern-match outer-variable capture over path-field coercions (`R129`), non-deterministic `Val` pointer-identity branching past generational eviction (`R73`), and missed checks on module files created after initial folder listing (`C127`).

Non-goals: duplicating [`/quest/m2/antt-facade-and-host-isolation.md`](/quest/m2/antt-facade-and-host-isolation.md) (PR `#129`, which already owns `N4`, `C128`, and `C112`), [`/quest/m2/antt-cache-soundness.md`](/quest/m2/antt-cache-soundness.md) (`C93`/`C104`/`C117`/`C125`), [`/quest/m2/antt-elaborator-axiom-soundness.md`](/quest/m2/antt-elaborator-axiom-soundness.md) (`E291`/`E280`/`C116`/`E273`), [`/quest/m2/antt-fail-closed-tactics-and-patterns.md`](/quest/m2/antt-fail-closed-tactics-and-patterns.md) (`grind`/`search` data witnesses, catch-all typos, axiom smuggling), or [`/quest/m2/harden-antt-judge-proved-values-and-meter.md`](/quest/m2/harden-antt-judge-proved-values-and-meter.md) (kernel/raw/wire/meter).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ close AnTT's remaining untracked `open (fix)` / mount bugs (`E289`, `R74`, `R129`, `R73`, `C127`) in one focused `[S]` `m2` quest cleanly disjoint from PR `#129`'s `N4`/`C128`/`C112` work (rejected: duplicating PR `#129`'s `.iantt`/`.oantt`/`Tc` edits or leaving `open (fix)` elaborator/matcher bugs unscheduled).

- **1. Reject symlink+`..` lexical mount traversal (`E289`, [`antt/crates/antt-elab/src/project/file.rs:114-126`](/antt/crates/antt-elab/src/project/file.rs#L114-L126)):**
  - Today `file.rs:125` resolves `antt-project.json` mount paths purely lexically via `file.with_file_name(written).components().collect()`, so `link/../other` resolves to a different directory than the OS path when `link` is a symlink.
  - Reject `Component::ParentDir` traversing across symlinked components (or canonicalize and verify no unexpected symlink escape relative to the project root).
- **2. Fix matcher negative cache serving stale `false` (`R74`, [`antt/crates/antt-tactics/src/matcher/kept.rs:120-137`](/antt/crates/antt-tactics/src/matcher/kept.rs#L120-L137)):**
  - In first readings (`self.under.is_none()`), `Fit::known` accepts a cached `it.yes == false` whenever `b.terms.starts_with(before)` (or unconditionally when `it.notes.is_none()`), serving a stale negative result after additional notes are added and causing `rw l at h` to skip a valid rewrite site.
  - Require exact note equality (`b.terms == before && b.levels == its`) for cached `false` entries whenever pattern variables could match with additional notes (or gate caching of `false` on `missed` being empty).
- **3. Fix pattern-match outer-variable capture over path-field coercions (`R129`, [`antt/crates/antt-matches/src/split.rs`](/antt/crates/antt-matches/src/split.rs)):**
  - At a family whose index is a coercion over a path field, compiled cases currently capture the outer variable as their own (`lower/carry.rs` / `split.rs`), making a clause compute a different term. Fix the binder/renaming in case compilation so the inner variable is preserved distinctly.
- **4. Fix value-table generational eviction non-determinism (`R73`, [`antt/crates/antt-values/src/machine.rs:41-42,1066-1166`](/antt/crates/antt-values/src/machine.rs#L1066-L1166)):**
  - `Machine::commit` hash-conses `Val`s across two `2^16`-row generations (`young`/`old`), so after eviction structurally identical values receive different `Val.0` offsets and an idle `let` can change blank solutions. Audit and eliminate semantic branching on `Val` offset/pointer identity in blank solving / unification (or preserve exact deduplication for values participating in blank-solving keys).
- **5. Fix folder-listing snapshot race (`C127`, [`antt/crates/antt-elab/src/project.rs`](/antt/crates/antt-elab/src/project.rs)):**
  - Re-check/refresh folder discovery or fail closed when a module file appears on disk after initial folder listing holds its `mod` line, instead of silently skipping its check.
- **Verification:**
  - Add unit and fixture regression tests for `E289`, `R74`, `R129`, `R73`, and `C127`, and update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) for each closed row.
  - Run `antt/devloop.sh --landing`, `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier pr` / `gate` with zero new axioms.

## Related

- [Fix AnTT kernel races, antt-values safe-Rust UB, antt-proved wire panics, and antt-meter fail-open](/quest/m2/harden-antt-judge-proved-values-and-meter.md) - companion `m2` AnTT kernel/wire/meter audit quest
- [Harden antt-facade error handling, tactic capability guards, and host TCB isolation](/quest/m2/antt-facade-and-host-isolation.md) - PR `#129` owns `N4`, `C128`, and `C112` (including host native-extension cache identity)
- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - sibling `m2` AnTT cache soundness quest (PR `#45`)
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - sibling `m2` AnTT elaborator soundness quest (PR `#48`)

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, `check-static.sh`, and `rattle-proofs`
- macos - verifies `rattle/bootstrap/check-static.sh`
