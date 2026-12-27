# Hygiene and verification guardrails

## Goal

Establish a lean, gated, cleanly verified baseline on `kixel-ai/rattle` before landing further compiler or AnTT changes: drop the 389 MB `antt/mathlib/` demo, wire path-scoped verification gates into [`quest.toml`](/quest.toml), and close the proof and bootstrap verification debt left by PR #6 (`61b15ed3e`).

Non-goals: new language features, compiler optimizations (tracked in `m1`/`m2`), or AnTT soundness redesign (tracked in `m2`).
