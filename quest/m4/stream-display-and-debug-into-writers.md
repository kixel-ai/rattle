# [L] Stream Display::fmt and Debug::fmt into any writer without gathering a String

## Goal

A `Display` impl that gives only `fmt`, every `{:?}` and other notation, every `dyn Display`/`dyn Debug` value and every `&dyn AnyArguments` writes straight to the underlying writer. Today each is gathered whole in a heap `String` first unless the writer lends one, so a writer that caps its output can't stop such an impl from filling memory.

Non-goals: changing the signature of users' `fmt` impls, or weakening the unconditional `Passes` clause of the formatting traits.

## Plan

Decided 2026-12-29 (orchestrator): ✅ split this from [PR #135](https://github.com/kixel-ai/rattle/pull/135), which lands linear leveled guards and unconditional `Passes` (rejected: holding those fixes behind this larger proof; making `fmt` generic over the writer, which breaks every impl's signature and still gathers `dyn` values).

- **What blocks the direct route:** `Formatter<'a, W = dyn Write>` and `W = &mut dyn Write` were both tried, and both fail with "this depends on itself": `Write::write_fmt` needs `Takes`, which needs `Formatter`, which needs `Write`. A `dyn` in a struct field also has only default ghost members, so the erased writer loses `Write`'s `failed` and `written`.
- **Erased writer:** give the formatter's default target a concrete type that hides its writer and isn't a `dyn Write`, with a hand-proved `unsafe impl Owns` that keeps `failed` and `written` as ghost state. Settle its shape in a small crate before touching std.
- **Formatter model:** `Display::fmt`, `Debug::fmt` and the notations state their clauses for a `String`, with `λ it. Some it` and `λ _. Some false`. State them for the erased writer, which can fail. That reaches the `Debug` lemmas and builders ([`Lemmas/Debug.antt`](/rattle/library/std/specs/Lemmas/Debug.antt), [`builders.rt`](/rattle/library/std/src/fmt/builders.rt)), whose text must stop at an error, `HasShown` ([`Lemmas/Fmt.antt`](/rattle/library/std/specs/Lemmas/Fmt.antt)), the derived certificates ([`Derive.antt`](/rattle/library/std/specs/Derive.antt), [`debugs.rt`](/rattle/compiler/proving/proof-terms/src/callees/calls/debugs.rt)) and the compiler crates' own `Display` and `Debug` proofs.
- **Then delete the gathering:** `fmt_to`'s buffer, `Write::string_for_fmt` and `GATHERED_BYTES` in [`fmt.rt`](/rattle/library/std/src/fmt.rt), and the limits in [`library/std/README.md`](/rattle/library/std/README.md) and [`THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) that describe it.
- **Tests:** a capped fixed-buffer `fmt::Write` stops a large `fmt`, `{:?}`, `dyn Display` and passed `Arguments` with bounded heap use, and an indenting writer sees each write.
- **Verification:** prove `library/std`, `//compiler:proved` and `//compiler:verdicts` with zero new axioms or unproved modules, after a seeded bootstrap whose stages 4 and 5 are byte-identical.

## Related

- [Linear leveled guards and unconditional Passes](https://github.com/kixel-ai/rattle/pull/135) - the PR that this was split from

## Hosts

- linux
- x86_64 - proves `library/std`, `//compiler:proved`, and `//compiler:verdicts`
