# [M] Expose public pre-hashed std::collections::HashTable and raw entry API

## Goal

Expose a safe, proved public `std::collections::HashTable<T>` (and `OccupiedEntry` / `VacantEntry` / `Entry` raw pre-hashed entry API) in `library/std` built over the existing proved `RawMap<T, ()>` ([`rattle/library/std/src/collections/hash_map.rt:44-49`](/rattle/library/std/src/collections/hash_map.rt#L44-L49), [`by_position.rt:10-139`](/rattle/library/std/src/collections/hash_map/by_position.rt#L10-L139), [`growing.rt:59-74`](/rattle/library/std/src/collections/hash_map/growing.rt#L59-L74))—adding no-key-upfront `entry(hash, eq, hasher)` and fallible `try_entry(hash, eq, hasher)` alongside `find`, `find_mut`, `find_entry`, `insert_unique`, `try_reserve`, `shrink_to`, `clear`, and `iter`—with exact `Allows.antt` / fallible contracts, zero compiler changes, zero `rattle/build/rattle` rebuild, and zero new axioms.

Non-goals: exposing the internal tag-only `hash_table::HashTable` struct directly ([`rattle/library/std/src/collections/hash_table.rt:45-50`](/rattle/library/std/src/collections/hash_table.rt#L45-L50), which owns only control bytes without `Slots` and relies on caller-maintained `IsLaidOut`), forcing a dummy `V` / `S: BuildHasher` via `HashMap::raw_entry`, implementing allocator parameterization or single-allocation `RawMap` layout here (owned by [`/quest/m4/allocator-generic-maps-and-sets.md`](/quest/m4/allocator-generic-maps-and-sets.md) and [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md), which `RawMap<T, ()>` will inherit automatically), or changing the SwissTable hash-bit contract.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#246`): ✅ expose a public `std::collections::HashTable<T>` wrapping proved `RawMap<T, ()>` (zero-sized `()`, preserving 4-byte `Slots<(u32, ())>` density) with a new no-key-upfront `entry` / `try_entry` surface in `m4` (pure `library/std`, zero compiler rebuild) (alternatives: exposing internal `hash_table::HashTable` rejected as unsafe/wrong abstraction since it holds only control tags without `Slots`; adding `HashMap::raw_entry` instead of `HashTable<T>` rejected as carrying an unused `V` and `BuildHasher` for index-table workloads like `HashTable<u32>`; fixing inline without a plan rejected because the public entry API, AnTT spec module, and OOM-atomicity contracts merit planned design and coordination with `m4`'s `RawMap` quests).

- **1. Reuse existing proved `RawMap<T, ()>` foundation (zero compiler edits):**
  - On `main`, `mod hash_table;` ([`rattle/library/std/src/collections.rt:15`](/rattle/library/std/src/collections.rt#L15)) is private and holds only control tags (`Block`); actual slot storage lives in `pub(crate) struct RawMap<K, V>` ([`hash_map.rt:44-49`](/rattle/library/std/src/collections/hash_map.rt#L44-L49)), which already proves pre-hashed closure-predicate operations (`find_by`, `get_by`, `get_mut_by`, `remove_by`, `replace_by` in [`by_position.rt:10-139`](/rattle/library/std/src/collections/hash_map/by_position.rt#L10-L139), `try_reserve_by` in [`growing.rt:59-74`](/rattle/library/std/src/collections/hash_map/growing.rt#L59-L74), and `Finds`/`Misses`/`IsHashed`/`Rehashes` in [`RawMap.antt:128-151`](/rattle/library/std/specs/Collections/RawMap.antt#L128-L151)).
  - Because `()` is zero-sized, wrapping `RawMap<T, ()>` keeps `Slots<(T, ())>` tight (4 B/slot for `T = u32`) and automatically inherits both `A: Allocator` and single-allocation layout once [`/quest/m4/allocator-generic-maps-and-sets.md`](/quest/m4/allocator-generic-maps-and-sets.md) and [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md) land.
  - Document the verified SwissTable hash-usage contract on `HashTable<T>`: [`window.rt:38-51`](/rattle/library/std/src/collections/hash_table/window.rt#L38-L51) and [`probe.rt:143-165`](/rattle/library/std/src/collections/hash_table/probe.rt#L143-L165) consume the caller's `u64` hash directly (low bits = home index, top 8 bits `hash >> 56` = 16-lane SIMD tag, upper bits = probe salt) with no extra hashing, while memory safety holds for arbitrary caller hashes ([`hash_table.rt:17-18`](/rattle/library/std/src/collections/hash_table.rt#L17-L18)).

- **2. Add no-key-upfront `entry` / `try_entry` over `RawMap<T, ()>`:**
  - Existing `RawMap::entry_by` ([`by_position.rt:92-108`](/rattle/library/std/src/collections/hash_map/by_position.rt#L92-L108)) requires constructing `key: K` upfront and hashing it via `hash_of(&key)`.
  - Add a key-deferred vacant entry (`VacantEntry<'a, T>` storing `map: &'a mut RawMap<T, ()>`, `hash: u64`, and `ghost has_room: { 0 < specs.raw.room map.old }`) alongside `OccupiedEntry<'a, T>` and `Entry<'a, T>`:
    - `entry(&mut self, hash: u64, eq: impl Fn(&T) -> bool + Unconditional + Drop, hasher: impl Fn(&T) -> u64 + Unconditional + Drop) -> Entry<'_, T>`
    - `try_entry(&mut self, hash: u64, eq: ..., hasher: ...) -> Result<Entry<'_, T>, AllocError>`: probes first via `find_by`; on miss, calls `try_reserve_by(1, hasher)?` *before* constructing `VacantEntry` so `Err(AllocError)` leaves the table completely unchanged (`self.new ≡ self.old`), and `VacantEntry::insert(self, value: T) -> OccupiedEntry<'a, T>` performs zero heap allocation (`no_more`!).
    - `OccupiedEntry::{get, get_mut, into_mut, remove}` and `VacantEntry::insert`.

- **3. Public `std::collections::HashTable<T>` surface, AnTT specs, and `Allows.antt`:**
  - Export `pub mod hash_table` (or `pub use` `HashTable` and entry types under `std::collections::hash_table` / `std::collections::HashTable`, keeping internal tag-table types private) with:
    - Constructors & sizing: `new`, `with_capacity`, `try_with_capacity`, `len`, `is_empty`, `capacity`, `reserve`, `try_reserve`, `shrink_to`, `try_shrink_to`, `clear`.
    - Lookup & mutation: `find`, `find_mut`, `find_entry`, `entry`, `try_entry`, `insert_unique`, `try_insert_unique`, `remove_entry`, `iter`, `iter_mut`, `drain` / `into_iter`.
  - Provide clean AnTT specifications in `rattle/library/std/specs/Collections/` (building directly on [`RawMap.antt:128-151`](/rattle/library/std/specs/Collections/RawMap.antt#L128-L151)'s `Finds`, `Misses`, `IsHashed`, and `Rehashes` predicates, proving lookup correctness when the caller's `hasher` agrees with stored entries and OOM atomicity on `try_reserve`/`try_entry`/`try_insert_unique`/`try_shrink_to`).
  - Add exact, tight [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) entries matching the underlying `RawMap` implementations:
    - `no_more` for `new`, `len`, `is_empty`, `capacity`, `find`, `find_mut`, `find_entry`, `VacantEntry::insert`, `OccupiedEntry::{get, get_mut, into_mut, remove}`, and `iter`/`iter_mut`.
    - `fallible_allocations` for `try_with_capacity`, `try_reserve`, `try_entry`, `try_insert_unique`, `try_shrink_to` (backed by a fallible `RawMap::try_shrink_by` that leaves the old table untouched on `Err(AllocError)`), `clear` (since [`RawMap::clear`](/rattle/library/third_party/hashbrown/std/src/collections/hash_map.rt#L126-L145) drops a `HashTable`, whose `Drop` is `fallible_allocations` at [`Allows.antt:164`](/rattle/library/std/specs/Allows.antt#L164)), and `Drop`.
    - `allocations` for infallible `with_capacity`, `reserve`, `entry`, `insert_unique`, `shrink_to` (wrapping [`RawMap::shrink_by`](/rattle/library/std/src/collections/hash_map/growing.rt#L136-L158), which allocates infallibly at [`Allows.antt:96`](/rattle/library/std/specs/Allows.antt#L96)), and `drain` (wrapping [`RawMap::drain`](/rattle/library/third_party/hashbrown/std/src/collections/hash_map.rt#L210-L217), which allocates a replacement table via `RawMap::with_capacity`).

- **4. Tests & verification (zero compiler rebuild):**
  - Add proved unit tests exercising `HashTable<u32>` (external arena-index pattern: `find`, `entry`/`try_entry` hit without allocating a new entry vs miss + `VacantEntry::insert`, `insert_unique` across multiple resizes, `remove_entry`, `clear`, `iter`, and pathological/colliding hashes including `hash = 0` and identical top bytes).
  - Add allowance compilation tests under `rattle/tests/programs/allowing/` verifying `find`, `VacantEntry::insert`, and `OccupiedEntry::remove` prove under `no_more`, and `try_with_capacity`/`try_reserve`/`try_entry` prove under `fallible_allocations`.
  - Run `quest test --tier pr` (reuses `main`'s cached `build/rattle` for `library/std`-only changes) and prove `//library/std`, `//compiler:proved`, `//compiler:verdicts`, and `//tests/programs/allowing/...` with zero new axioms or `unproved` modules.

## Closes

- [#246](https://github.com/kixel-ai/rattle/issues/246)

## Related

- [Parameterize HashMap, HashSet, BTreeMap, and BTreeSet by A: Allocator](/quest/m4/allocator-generic-maps-and-sets.md) - sibling `m4` quest parameterizing `RawMap` by `A: Allocator`
- [Optimize RawMap (HashMap) to a single heap allocation](/quest/m4/hashmap-single-alloc.md) - downstream `m4` layout optimization automatically inherited by `HashTable<T>` over `RawMap<T, ()>`

## Hosts

- linux
- x86_64 - proves `//library/std` and `//tests/programs/allowing/...` using cached `build/rattle` and runs `HashTable` tests
