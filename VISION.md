# Vision

**Make Rattle + AnTT the fastest, highest-assurance, self-verifying systems language and proof engine we ship — powering every core in our stack (`rattle2`/`snek`, `moq`, `kodecs`, `klaw`, and eventually our own compiler and proof kernel).**

`kixel-ai/rattle` is an actively owned fork of frozen `anthropics/rattle` (`3237c1496`). Upstream is frozen; we do not preserve compatibility layers or research-preview ceilings out of inertia. We own the language, compiler, proof assistant (AnTT), program logic, machine model, and standard library, and we push aggressively for **end-to-end formal truth** and **fast agent iteration speed** together.

## Bold bets

- **Fast `main` merges (≤10 min goal), async `release-gate` / `stable` for full sweeps:**
  - Every second of compute must earn its keep: keep `main` merges fast (≤10 min goal, never masked by artificial timeout cutoffs) via affected-only proving, cached verified `main` compiler reuse + warmed Bazel remote cache, parallel 1-stage `-O3 --profile` `rattle-dev` + cached PGO `image` builds, sharded per-program tests, fast non-LTO smoke checks, and fail-fast `--nokeep_going` — plus native zstd proof interfaces with `--no-cache` and sound per-function incremental verdicts so 1-line compiler, logic, stdlib, or AnTT edits prove in seconds to minutes.
  - Push all expensive repo-wide verification — full 5-stage byte-identical `stage4 == stage5` bootstrap, full `//compiler:{proved,verdicts,runs}` + `//tests/...` sweeps, fat-LTO `bootstrap-static`, full `antt/devloop.sh` + differential oracles + `recursion-audit`, and broad `reference-proofs` — asynchronously off `main` to block `stable` promotion (`release-gate`) and releases, paired with automated bisect/revert.
- **Shrink the trusted computing base toward zero Rust and zero unproved gaps:**
  - **Self-host the proof kernel in proved native Rattle:** replace AnTT's unverified fast Rust kernel (`antt/kernels/judge`) and `rattle`'s 142 `extern "Rust"` FFI axioms with a proved native-Rattle kernel backed by an open in-tree soundness proof, making `rattle` itself a verified binary rather than *"no theorem covers it"*.
  - **Close every soundness & TCB hole, fail closed everywhere:** eliminate all open `F`-class AnTT cache/elaborator/contract-pattern bugs, authenticate all MIR exports (`ProvedMir`/`ConditionalMir`), require explicit `--unproved`, and run automated independent `recheck.sh` (`KERNEL=both`) plus differential oracles across the trusted frontend (`rattle/tests/random` vs interpreter/`rustc`) and `x86-model` (Lean ↔ AnTT).
  - **Formalize surface-to-MIR semantics:** stop accepting *"the frontend silently miscompiles some programs"* as permanent; shrink the frontend by deleting `#![dialect(Rust)]`, then formally verify or translation-validate surface Rattle lowering to MIR.
  - **Zero `unproved` stdlib modules:** burn down all 12 remaining `unproved` modules in `rattle/library/{core,alloc,std}` to zero and ban `unproved` in `//library/...` mechanically.
- **One clean codegen architecture — ship ASAP now, converge on full verification:**
  - **Immediate multi-arch velocity (`mir2llvm` + `mir2llvm-tv`):** route non-x86-64 targets (`aarch64-linux`, `aarch64-darwin`, `wasm32`), fast dev builds, and new SIMD/crypto/hosted-`io_uring` codegen through `kixel-ai/rattle2`'s `mir2llvm` + `mir2llvm-tv` translation validation, fed by authenticated proved MIR and sound separation-logic optimization metadata (`noalias`, `inbounds`, pre-scalarized MIR).
  - **Keep verified x86-64 O3 lean and green:** keep `x86-model` and verified `baseline`/`optimizing` x86-64 intact for self-hosting and end-to-end verified Linux binaries while deleting redundant middle layers — starting with retiring `codegen/quick` + `passes/quick-specialize` (~610k lines / 26% of the backend).
  - **Long-term convergence:** extend end-to-end verified machine code beyond x86-64 only once `mir2llvm-tv` or a deliberately planned native convergence pays off; do not add any non-x86-64 ISA backend (verified or unverified) inside `rattle/compiler/backend` until that step is explicitly planned.
- **Native Rattle only — ruthless pruning over legacy compatibility:**
  - Delete `#![dialect(Rust)]` and `lang/rust` completely (migrating test, example, tool, and harness files mechanically to native `.rt` rather than carrying a second language in the trusted frontend).
  - Delete dead upstream demos, `proves_on_build = False` crutches, regex-scraped `BUILD.bazel` shell scripts, and unproved/redundant layers whenever a cleaner architecture exists.
- **Agent-first, mechanically gated development:**
  - Every invariant that can be a compiler error, kernel assertion, differential oracle, or `quest.toml` gate must be mechanized — never left as prose. Make mistakes cheap via isolated worktrees, atomic artifact writes, fail-closed stamps, and fast local reproducers so agents can iterate rapidly without fear.

## Anti-goals

- **No unverified shortcuts in shipped compiler, logic, or stdlib:** never merge unproved edits, new axioms, or weaker contracts to ship faster; make proving faster instead.
- **No Rust-dialect (`.rs`) compatibility or upstream-parity shims:** native `.rt` → MIR only; make clean breaking internal changes when they yield a simpler, sounder design.
- **No non-x86-64 ISA backends inside `rattle/compiler/backend` (verified or unverified) ahead of an explicit convergence plan:** off-x86-64 ships through `mir2llvm` + `rattle/bootstrap/build-static.sh` (and `mir2llvm-tv`).
- **No trading soundness for speed:** never disable overflow checks, weaken cache/axiom validation, or hide slow proofs behind skipped gates or stale artifacts.
