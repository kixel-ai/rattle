# [M] Phase 4: Prove antt-kernel soundness in AnTT and retire Rust kernel FFI in rattle

## Goal

Close the final trust-base gap in [`VISION.md`](/VISION.md)'s self-hosting proof-kernel bet: (1) establish an open, in-tree AnTT soundness specification and proof for `rattle/compiler/antt-kernel/` (every declaration that it admits is derivable by formalized typing rules; that those rules prove no ⊥ stays a stated trust assumption), and (2) make `rattle` check its verdicts through `antt-kernel`, so that the unverified Rust fast kernel (`antt/kernels/judge`) leaves its trust base, and so does the part of the **127 `extern "Rust"`** functions in [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) whose answers `rattle` trusts as a kernel's. The functions that build terms and modules for `antt-elab` stay as long as it is in Rust. No answer of theirs can admit an ill-typed term, but they and the elaborator still decide which statement each theorem states, so that stays trusted. The [`verified`](/rattle/compiler/cli/verified/src/main.rt) binary already has no foreign code, so it is no milestone here.

Non-goals: running before Phase 3 ([`/quest/m3/proved-native-rattle-antt-kernel-inductives.md`](/quest/m3/proved-native-rattle-antt-kernel-inductives.md)) reaches 100% differential parity with `antt/kernels/proved`, or rewriting the elaborator (`antt-elab`) in Rattle. A proved kernel that checks every admitted term takes the elaborator out of the trust in *"this term has this type"*, but not in *"this text means this term"* ([`antt/docs/overview.md`](/antt/docs/overview.md)): a fault there can still change which statement is proved. Ending that trust would need proved code that compares each admitted type with the statement that `rattle` meant, and is a quest of its own.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; renumbered to Phase 4 to match Phase 1's outline): ✅ track Phase 4 of [`VISION.md`](/VISION.md)'s self-hosting proof-kernel bet in `m3`, gated on Phase 3, explicitly targeting both the open in-tree soundness proof and retiring Rust kernel FFI axioms in `rattle` so `rattle`'s verifier becomes a genuinely proved binary rather than *"no theorem covers it"* (rejected: leaving kernel soundness and FFI retirement untracked).

- **1. Open in-tree soundness specification & proof for `rattle/compiler/antt-kernel/`:**
  - Formalize AnTT's core typing/conversion rules in `rattle/compiler/antt-kernel/specs/` and prove soundness of `antt-kernel`'s admission decisions (every accepted core wire declaration satisfies the formalized typing judgment, with zero axioms and zero `unproved` modules).
  - This is less than upstream's unpublished Lean theorem for `antt/kernels/proved`, which also gives an accepted set without axioms a model ([`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md)). AnTT can't prove the consistency of all its own rules. So say in the docs which of the two theorems each kernel has, list the consistency of the rules as trusted for `antt-kernel`, and keep the recheck by `antt/kernels/proved` for those who want the model. A model of a part of the rules, in a larger universe, would be a quest of its own.
  - Verify the soundness proof independently using both `antt/kernels/proved` and `antt-kernel` itself (`recheck.sh` self-checking).
- **2. Retire Rust kernel trust from `rattle` (`rattle/compiler/antt/src/facade.rt`, `rattle/compiler/cli/`):**
  - Audit all **127 `extern "Rust"`** functions in [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) and split the calls that elaborate from those that decide whether a term is well typed: wire `rattle`'s verdict/recheck boundary to validate elaborated core wire output through the proved native-Rattle `antt-kernel` directly inside Rattle, removing `antt/kernels/judge` from the TCB. Done means that no answer of a foreign function decides whether a proof is accepted ([`rattle/compiler/cli/rattle/BUILD.bazel`](/rattle/compiler/cli/rattle/BUILD.bazel), which now has `axioms = ["antt"]`): a test with a facade that accepts a wrong proof still has to end in a refusal. A facade that swaps the statement for a weaker one, and proves that, is not refused; say so beside the test.
  - Update [`rattle/docs/THREAT_MODEL.md`](/rattle/docs/THREAT_MODEL.md), [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md), and [`antt/docs/overview.md`](/antt/docs/overview.md) to reflect the proved native-Rattle kernel and the consistency assumption above, and narrow the trusted part to what this ends: `antt/kernels/judge` and the facade's verdicts leave it, while the elaborator's and the facade's choice of statement stays listed as trusted.
- **3. Verification & bootstrap:**
  - Run a full seeded 5-stage `stage4 == stage5` bootstrap confirming byte-identical stages, run `recheck.sh` verifying `antt-kernel` and `rattle`'s verdict checking independently, and pass `quest test --tier gate`.

## Required

- [Phase 3: Implement inductive eliminators and full declaration admission in antt-kernel](/quest/m3/proved-native-rattle-antt-kernel-inductives.md) - completes the native-Rattle cubical checker with 100% `kernels/proved` parity before proving soundness and wiring into `rattle`

## Related

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - Phase 1 foundation
- [Phase 2: Implement typed conversion, Π/records with η, and cubical Kan operations in antt-kernel](/quest/m3/proved-native-rattle-antt-kernel-checker.md) - Phase 2 core conversion and Kan operations
- [Harden antt-facade error handling, tactic capability guards, and host TCB isolation](/quest/m2/antt-facade-and-host-isolation.md) - open PR `#129` hardens the existing `facade.rt` boundary until Phase 4 retires kernel trust

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...`, runs seeded 5-stage bootstrap, `recheck.sh`, and `quest test --tier gate`
