# [M] Migrate compiler tests, Bazel harnesses, tools, and examples off Rust dialect

## Goal

Mechanically migrate all non-`lang/rust` `#![dialect(Rust)]` and `.rs` files in `rattle/compiler/**/tests/**`, `rattle/compiler/test-harness/`, [`rattle/bazel/harness/plain.rt`](/rattle/bazel/harness/plain.rt), [`rattle/bazel/harness/with_io.rt`](/rattle/bazel/harness/with_io.rt), `rattle/tools/{tracer,frames,stack-depth,format,float-constants}`, `rattle/examples/{ray_tracer,zlib}`, and non-`lang/rust` tests under `rattle/library/` off `#![dialect(Rust)]` and `.rs` into native Rattle `.rt`, unblocking full deletion of `#![dialect(Rust)]` from the compiler and standard library.

Non-goals: migrating the 5 production interpreter/stdlib modules (owned by open PR `#85`, [`/quest/m4/migrate-off-rust-dialect.md`](/quest/m4/migrate-off-rust-dialect.md)), migrating `rattle/tests/` or `rattle/reference/tests/` (owned in parallel by [`/quest/m2/migrate-tests-off-rust-dialect.md`](/quest/m2/migrate-tests-off-rust-dialect.md)), touching genuine Rust `rustc` crates (`rattle/compiler/antt-facade`, `rattle/bootstrap/image`), or deleting `Dialect::Rust` and `lang/rust` (owned by [`/quest/m4/delete-rust-dialect-and-lang-rust.md`](/quest/m4/delete-rust-dialect-and-lang-rust.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ split remaining Rust-dialect migration into two parallel `[M]` quests (`tests/` vs `compiler/tools/examples/harness`) so all ~713 `#![dialect(Rust)]` and non-Rust-crate `.rs` files convert cleanly before deleting the dialect from the compiler (rejected: leaving `#![dialect(Rust)]` in harnesses/tools/examples permanently).

- **Migrate Bazel test harnesses and `rattle/compiler/test-harness/` ([`rattle/bazel/harness/plain.rt`](/rattle/bazel/harness/plain.rt), [`rattle/bazel/harness/with_io.rt`](/rattle/bazel/harness/with_io.rt)):**
  - Remove `#![dialect(Rust)]` from `plain.rt`, `with_io.rt`, and `rattle/compiler/test-harness/` so `rattle_test` harnesses compile as pure native `.rt` without pulling in `lang::rust`.
- **Migrate compiler crate unit tests, generator scripts, and `rattle/library/` tests:**
  - Convert `#![dialect(Rust)]` and `.rs` test sources under `rattle/compiler/{backend,proving,borrowck,driver,elaborate,resolve,base,traits,interpreter,types,syntax,cli,typeck,pool,mir,lower,encoding,body,antt}/**/tests/**` (including symlinked `rattle/third_party/` targets such as `elaborate/tests/errors/rows.rt`) and `rattle/library/**/tests/**` (excluding `lang/rust` tests) to native `.rt` with explicit `#[derive(Drop)]`, native `Eq`/`Ord`/`Hash`, and native arithmetic.
  - Remove `#![dialect(Rust)]` from the compiler generator and test shell scripts: [`rattle/compiler/cli/source-hash/quote.sh:7`](/rattle/compiler/cli/source-hash/quote.sh#L7), [`rattle/compiler/proving/logic-hashes/quote.sh:7`](/rattle/compiler/proving/logic-hashes/quote.sh#L7), and [`rattle/compiler/backend/tests/steps.sh:128`](/rattle/compiler/backend/tests/steps.sh#L128) (so generated compiler crates compile as native `.rt` before `delete-rust-dialect-and-lang-rust.md` drops the dialect).
  - Note: if [`/quest/m2/retire-quick-backend.md`](/quest/m2/retire-quick-backend.md) lands first, `codegen/quick/tests` and `passes/quick-specialize/tests` are already deleted; otherwise migrate them cleanly so builds stay green in either merge order.
- **Migrate `rattle/tools/` and `rattle/examples/`:**
  - Remove `#![dialect(Rust)]` and rename Rattle `.rs` files to `.rt` across `rattle/tools/{tracer,frames,stack-depth,format,float-constants}` and `rattle/examples/{ray_tracer,zlib}` (including their symlinked `rattle/third_party/{pbrt,embree,http,rust,rust-blog,comprehensive-rust}` sources such as the ray tracer's `ray.rt` and `numbers.rt`), preserving all proved verdicts (`rattle_format_verdict_test`, `stack_depth_verdict_test`, `tracer_verdict_test`, `examples/zlib`, `examples/ray_tracer`).
- **Verification & bootstrap:**
  - Confirm `rg -L -l 'dialect\(Rust\)' rattle/compiler rattle/bazel rattle/tools rattle/examples rattle/library --glob '!**/lang/rust/**' --glob '!rattle/compiler/resolve/src/collect/options.rt' --glob '!rattle/compiler/cli/src/messages/compile.rt' --glob '!rattle/compiler/interpreter/src/language/{operators,floats}.rt' --glob '!rattle/library/std/src/net.rt' --glob '!rattle/library/std/src/sync/barrier.rt' --glob '!rattle/library/third_party/rust/std/src/os/unix/net.rt'` (following symlinks into `rattle/third_party/`) returns zero hits.
  - Because `quote.sh` generates compiler crates (`source-hash` and `logic-hashes`), rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), then run `bazel test //compiler:proved //compiler:verdicts //compiler:runs //tools/... //examples/...` and `quest test --tier gate` on `x86_64-linux` with zero new axioms.

## Related

- [Migrate production interpreter and stdlib modules off Rust dialect](/quest/m4/migrate-off-rust-dialect.md) - open PR `#85` migrates the 5 production interpreter/stdlib modules
- [Migrate test suites off Rust dialect and .rs files to native .rt](/quest/m2/migrate-tests-off-rust-dialect.md) - parallel sibling migration quest covering `rattle/tests/` and `rattle/reference/tests/`
- [Delete Rust dialect and lang/rust from compiler, reference, and stdlib](/quest/m4/delete-rust-dialect-and-lang-rust.md) - downstream deletion quest blocked on this migration
- [Retire codegen/quick and passes/quick-specialize (~610k lines)](/quest/m2/retire-quick-backend.md) - deletes `codegen/quick/tests` if it lands first

## Hosts

- linux
- x86_64 - verifies `//compiler:proved`, `//compiler:verdicts`, `//compiler:runs`, `//tools/...`, and `//examples/...`
