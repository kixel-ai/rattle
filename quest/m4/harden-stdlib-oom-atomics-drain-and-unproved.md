# [M] Gate out_of_memory vacuity, reject invalid atomic orderings, and fix drain, transmute, and unproved stdlib traps

## Goal

Eliminate five high-frequency stdlib/core misuse traps across proved and unproved builds: restrict `alloc::out_of_memory()` and `handle_alloc_error()` so `#[total]` code cannot vacuously satisfy arbitrary contracts with a direct call, reject impossible `core::sync::atomic::Ordering` values on `load`/`store`/`compare_exchange`/`fence`, enforce `size_of::<From>() == size_of::<To>()` at compile time in `core::mem::transmute`, prove or explicitly feature-gate safe public APIs currently hidden in `unproved` stdlib modules, and fix `Vec::drain` / `VecDeque::drain` leak amplification and `RawMap::drain` / `RandomState` allocation/syscall traps.

Non-goals: changing `HashMap::new()`'s fixed-seed `FoldState` default (already settled in [`/quest/m1/seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md)), removing `Vec::push`/`Box::new` from `#[total]` functions, or duplicating PR `#56`'s `Ordering::Relaxed` memory-model weakening and direct RMW lowering.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ gate direct `out_of_memory`/`handle_alloc_error` calls, reject impossible `atomic::Ordering` via `requires` + runtime checks (preserving `Ordering` source compatibility across 288 valid call sites), enforce compile-time `transmute` size checks, prove or gate safe items in `unproved` stdlib modules, and fix `drain`/`RandomState` in place (rejected: inverting `Vec::push`/`Box::new` out of `#[total]` globally; splitting `Ordering` into 3 incompatible enums across 288 call sites; replacing `HashMap::new()`'s `FoldState` default against PR `#34`'s settled decision).

- **Gate `out_of_memory()` and `handle_alloc_error()` vacuity ([`rattle/library/alloc/src/alloc.rt`](/rattle/library/alloc/src/alloc.rt#L50-L55), [`alloc/by_layout.rt`](/rattle/library/alloc/src/alloc/by_layout.rt#L66-L70)):**
  - Today `pub fn out_of_memory() -> !` and `pub fn handle_alloc_error(_: Layout) -> !` carry `#[total]` + `ensures { ⊥ }`, letting any `#[total] #![never_panics]` function satisfy an arbitrary `ensures` vacuously with zero axioms.
  - Make `out_of_memory()` crate-internal (`pub(crate)` / restricted to allocator internals) and mark `handle_alloc_error()` `#[partial]` (or require an explicit `unsafe`/allocator capability), migrating the ~40 internal `library/`/`compiler/` call sites cleanly and adding a negative test confirming external `#[total]` code cannot call `std::alloc::out_of_memory()`.
- **Reject impossible `core::sync::atomic::Ordering` values ([`rattle/library/core/src/sync/atomic/plain.rt`](/rattle/library/core/src/sync/atomic/plain.rt#L80-L100), [`updates.rt`](/rattle/library/core/src/sync/atomic/updates.rt#L96-L171), [`atomic.rt`](/rattle/library/core/src/sync/atomic.rt#L23-L35)):**
  - Today `load(Release|AcqRel)`, `store(Acquire|AcqRel)`, `compare_exchange(..., Release|AcqRel)` / failure stronger than success, and `fence(Relaxed)` / `compiler_fence(Relaxed)` compile, prove, and execute silently — masking real synchronization bugs (especially once PR `#56` weakens `Ordering::Relaxed`).
  - Add proved `requires` predicates (`IsLoadOrder`, `IsStoreOrder`, `IsFailureOrder`, `IsFenceOrder`) to `Atomic::{load, store, compare_exchange, compare_exchange_weak}` and `fence`/`compiler_fence` so invalid orderings fail proof checking immediately (plus runtime panic guards in unproved/dialect builds matching Rust std).
- **Compile-time size check in `core::mem::transmute` & numeric consistency ([`rattle/library/core/src/mem/bytes.rt`](/rattle/library/core/src/mem/bytes.rt#L9-L33), [`core/src/num.rt`](/rattle/library/core/src/num.rt#L58-L63), [`num/floats.rt`](/rattle/library/core/src/num/floats.rt#L134-L185)):**
  - Replace `transmute`'s runtime `assert!` size check with a compile-time check (compiler intrinsic / const assertion) so mismatched `transmute::<u32, u64>` fails at compile time even in unproved builds.
  - Align `f64::sqrt`'s unchecked `NotNan` `requires` with `f32::sqrt`'s total `choose_bits` contract and add missing `ensures` on `to_degrees`/`to_radians`.
- **Prove or gate safe public items in `unproved` stdlib modules ([`rattle/library/core/src/mem/unproved.rt`](/rattle/library/core/src/mem/unproved.rt#L11-L36), [`rattle/library/alloc/src/alloc/unproved.rt`](/rattle/library/alloc/src/alloc/unproved.rt#L9-L31), [`vec/unproved.rt`](/rattle/library/alloc/src/vec/unproved.rt#L10-L15), [`rattle/library/std/BUILD.bazel`](/rattle/library/std/BUILD.bazel#L11-L17)):**
  - Today safe public functions like `MaybeUninit::zeroed()`, `Box::{new_uninit, new_zeroed, write}`, and `Vec::spare_capacity_mut()` live in `unproved` modules, so caller libraries build and prove cleanly only to fail late at binary verdict time.
  - Prove the safe wrappers (`MaybeUninit::zeroed`, `Box::new_uninit`, `Box::new_zeroed`, `Box::write`, `Vec::spare_capacity_mut`) over existing proved `Slot`/`allocate_zeroed`/capacity primitives, and gate any genuinely unproved stdlib items behind an explicit `unproved` namespace or feature so verified crates fail fast at compile time.
- **Fix `Vec::drain` / `VecDeque::drain` leak amplification, `RawMap::drain` redundant allocation, and `RandomState` double-syscall panic ([`rattle/library/alloc/src/vec/drain.rt`](/rattle/library/alloc/src/vec/drain.rt#L38-L55), [`std/src/collections/vec_deque/drain.rt`](/rattle/library/std/src/collections/vec_deque/drain.rt#L53-L74), [`hash_map.rt`](/rattle/library/std/src/collections/hash_map.rt#L210-L217), [`random_state.rt`](/rattle/library/std/src/collections/hash_map/random_state.rt#L21-L39)):**
  - Fix `Vec::drain` and `VecDeque::drain` to keep `0..start` intact in `self` (`len = start`) instead of replacing `self` with an empty collection (so leaking a `Drain` never wipes and leaks untouched prefix elements, and `String::drain` matches consistently).
  - Fix `RawMap::drain` to drain in place instead of allocating a full second `RawMap::with_capacity(self.capacity())` (eliminating unexpected OOM aborts when draining large maps).
  - Fix `RandomState` to fetch 16 bytes in one `getrandom` call (or derive from a thread-local CSPRNG seed) and expose a fallible `RandomState::try_new() -> Result<Self, io::Error>`.
- **Verification & bootstrap:**
  - Add unit and negative proof tests covering: invalid `atomic::Ordering` refusals, compile-time `transmute` size-mismatch failure, proved `MaybeUninit::zeroed` / `Box::new_zeroed` / `Vec::spare_capacity_mut`, `mem::forget(vec.drain(mid..))` preserving `0..mid`, zero-allocation `RawMap::drain`, and `RandomState::try_new`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` if compiler `transmute` checking changes (byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Weaken Ordering::Relaxed to true relaxed semantics and use direct atomic RMWs](/quest/m2/relaxed-atomics-and-direct-rmw.md) - open PR `#56` weakens `Ordering::Relaxed`, making invalid ordering rejection critical
- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - PR `#34` keeps `FoldState` default on `HashMap::new()` and adds `SeededFoldState`
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - complementary `m4` stdlib contract hardening (PR `#32`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` (if `transmute` check touches compiler) and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
