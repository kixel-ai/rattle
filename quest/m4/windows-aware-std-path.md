# [M] Add proved Windows-aware std::path semantics under #[cfg(target_os = "windows")]

## Goal

Add proved Windows `std::path` semantics (`MAIN_SEPARATOR = '\\'`, dual `'/'`/`'\\'` separator recognition, WTF-8 `&[u8]` representation preserving `RefPath<'a>`/`RefOsStr<'a>` layout, `PrefixComponent` / `Prefix` drive-letter, UNC, verbatim, and device prefix parsing, Windows `absolute`/`is_absolute`/`has_root`, and proved pure `#[total]` Windows `PartialEq`/`Ord`/`Hash`/`Components`/`DoubleEndedIterator` specs) gated under `#[cfg(target_os = "windows")]` without weakening Unix `Path` proofs or adding axioms, completing `#236`.

Non-goals: introducing runtime host-OS switching into `std::path` (which would pollute pure `#[total]` equality/ordering/hashing contracts with host state), changing `OsStr`/`Path`'s `&[u8]` representation to `&[u16]`, implementing general Windows filesystem syscalls (`CreateFileW` / `ReadDir` beyond `current_dir()` from `/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md`), adding native Windows codegen to `rattle/compiler/backend`, or running native Windows proving (cross-proving `x86_64-windows` MIR *on Linux* does not violate [`quest/README.md`](/quest/README.md)'s non-goal of native Windows proving).

## Plan

Decided 2027-01-01 (maintainer, `/quest-import` `#236`/`#241`/`#252`): ✅ gate Windows `std::path` semantics behind compile-time `#[cfg(target_os = "windows")]` on top of [`/quest/m2/multi-os-build-target-and-cfg-target-os.md`](/quest/m2/multi-os-build-target-and-cfg-target-os.md) and [`/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md`](/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md), keeping `Path` operations pure `#[total]` functions over WTF-8 `&[u8]` bytes, leaving Unix `Path` proofs untouched, and closing `#236` only once both parts are done (rejected: runtime host-family `Path` parameterization inside a single target-independent MIR, which breaks compile-time `pub const MAIN_SEPARATOR` and injects runtime OS state into pure `Eq`/`Ord`/`Hash` specs; switching `OsStr` to UTF-16 `&[u16]`, which breaks `RefOsStr`/`RefPath` layout across `std`).

- **1. Windows separators & WTF-8 byte representation (`rattle/library/std/src/path.rt`):**
  - Gate [`MAIN_SEPARATOR` and `MAIN_SEPARATOR_STR`](/rattle/library/std/src/path.rt#L38-L44) under `#[cfg(target_os = "windows")]` (`'\\'` / `"\\"`) vs `#[cfg(not(target_os = "windows"))]` (`'/'` / `"/"`), and update `is_separator(character: char)` so Windows treats both `'\\'` (`92`) and `'/'` (`47`) as path separators while Unix treats only `'/'` as a separator.
  - Keep `RefPath<'a> { bytes: &'a [u8] }` ([`rattle/library/std/src/path.rt:64-67`](/rattle/library/std/src/path.rt#L64-L67)) and `PathBuf` as WTF-8 byte slices on Windows (matching Rust's `std::ffi::OsStr` representation). Because `'\\'` (`0x5c`), `'/'` (`0x2f`), `':'` (`0x3a`), `'.'` (`0x2e`), `'?'` (`0x3f`), and ASCII drive letters `A`–`Z`/`a`–`z` are single-byte ASCII code units that never appear as WTF-8 continuation bytes (`0x80..=0xbf`), byte-level prefix and separator scanning is sound on arbitrary WTF-8 slices without decoding UTF-16.

- **2. `PrefixComponent` and Windows prefix parsing (`rattle/library/std/src/path/components.rt`):**
  - Replace the Unix-only uninhabited prefix assumption ([`rattle/library/std/src/path/components.rt:10-39,74-82,211-254`](/rattle/library/std/src/path/components.rt#L10-L39), where Unix `Components` proves `types.Prefix _ ↦ ⊥`) with `#[cfg(target_os = "windows")]` `Prefix` / `PrefixComponent<'a>` parsing covering standard Windows prefix forms:
    - Verbatim prefixes (`\\?\...`, `\\?\UNC\server\share`, `\\?\C:`), where `'/'` is **not** treated as a separator and `.`/`..` normalization is suppressed per Win32 verbatim rules.
    - Device namespace prefixes (`\\.\...`).
    - UNC prefixes (`\\server\share` and `//server/share`).
    - Drive prefixes (`C:` — `Disk(b'C')`, ASCII case-insensitive drive letter comparison for equality/ordering/hashing matching Rust `std::path::Prefix`).
  - Keep `Component::RootDir` rendering as `"\\"` on Windows (`[92]`) vs `"/"` on Unix (`[47]`), and ensure `PrefixComponent::kind()` exposes the parsed `Prefix<'a>` variant cleanly while Unix retains its zero-cost uninhabited prefix proof (`types.Prefix _ ↦ ⊥`).

- **3. Windows `has_root`, `is_absolute`, `is_relative`, `join`, `push`, and `absolute` (`rattle/library/std/src/path.rt`, `rattle/library/std/src/path/queries.rt`):**
  - Update [`has_root` / `is_absolute` / `is_relative`](/rattle/library/std/src/path.rt#L120-L138) under `#[cfg(target_os = "windows")]`:
    - `has_root()` is true when the path has a `RootDir` (either leading separator `\foo` or verbatim/UNC/device prefix with root, or `C:\foo`).
    - `is_absolute()` requires **both** a prefix and a root (e.g. `C:\foo`, `\\server\share\foo`, `\\?\C:\foo`), so drive-relative `C:foo` and root-relative `\foo` return `is_absolute() == false` (whereas on Unix `is_absolute() == has_root()`).
  - Update `PathBuf::push` / `RefPath::join` so pushing a path with a prefix or root replaces the receiver cleanly per Windows rules (while preserving `C:` + `\foo` → `C:\foo` vs `C:\a` + `D:b` → `D:b`, and using `MAIN_SEPARATOR` `'\\'` when inserting a separator).
  - Update [`rattle/library/std/src/path/queries.rt:14-34`](/rattle/library/std/src/path/queries.rt#L14-L34) (`absolute()`) under `#[cfg(target_os = "windows")]` so it no longer assumes POSIX `"//"` / `"/"` roots and resolves relative, root-relative (`\foo`), drive-relative (`C:foo`), UNC, and verbatim paths using Windows `env::current_dir()` (ported by [`/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md`](/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md)) or an optional modeled `GetFullPathNameW` hosted call in `rattle/logic/windows/` when per-drive cwd lookup is required, failing closed on native `x86_64-linux`.

- **4. Proved pure `#[total]` Windows `Path` AnTT specifications (target-scoped `specs/` & `proofs/`):**
  - Keep the existing Unix specifications ([`rattle/library/std/specs/System/Path.antt:25-71`](/rattle/library/std/specs/System/Path.antt#L25-L71), [`rattle/library/std/specs/System/Path/Parts.antt:18-62`](/rattle/library/std/specs/System/Path/Parts.antt#L18-L62)) completely intact under Unix target selection.
  - Add pure `#[total]` Windows component, prefix, ordering, and hashing specifications and proofs under the target-scoped `.antt` layout from [`/quest/m2/multi-os-build-target-and-cfg-target-os.md`](/quest/m2/multi-os-build-target-and-cfg-target-os.md) (mirroring `Path.antt`'s `total`, `same_components`, and `same_hash` laws):
    - Dual-separator splitting (`47` `'/'` or `92` `'\\'` outside verbatim prefixes; only `92` `'\\'` inside verbatim prefixes).
    - `Component` kind ordering (`Prefix < RootDir < CurDir < ParentDir < Normal`) with proved total order (`IsTotalOrder`), `Eq`/`Ord` consistency, and `Hash` congruence (`same_hash`: equal component sequences—including `a/b\.` == `a\b` and drive-letter case normalization `c:\a` == `C:\a`—produce identical hash states).
    - Bidirectional `Iterator` and `DoubleEndedIterator` proofs (`WalksOn` and `WalksBack`) showing `Components::next` and `Components::next_back` yield exact reverses of the same component list on Windows paths, including prefixes, trailing separators, and verbatim paths.

- **5. Tests & verification:**
  - Add comprehensive proved unit tests under `rattle/tests/library/` gated for `#[cfg(target_os = "windows")]` (and negative/parity tests for `#[cfg(unix)]`) covering:
    - Drive prefixes (`C:`, `C:\`, `c:/foo`), UNC (`\\server\share\file`, `//server/share/file`), verbatim (`\\?\C:\a/b`, `\\?\UNC\s\sh`), and device (`\\.\COM1`) paths.
    - `has_root` / `is_absolute` / `is_relative` edge cases (`\foo`, `C:foo`, `C:\foo`, `\\server\share`).
    - Forward vs reverse `Components` iteration, `parent()`, `file_name()`, `join()`/`push()`, `PartialEq`/`Ord`/`Hash` consistency across `'/'` vs `'\\'` and drive-letter casing, and `absolute()` (using Windows `current_dir()`).
  - Cross-prove `//library/std` and tests under both `x86_64-linux` and `x86_64-windows` targets on `x86_64-linux` via [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh), and run `quest test --tier pr` and `quest test --tier gate` (`//library/...`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or `unproved` modules.

## Required

- [Add multi-OS BuildTarget, #![targets(...)], per-OS Host selection, and #[cfg(target_os/...)]](/quest/m2/multi-os-build-target-and-cfg-target-os.md)
- [Parameterize std::env host identity, startup, current_exe, env paths, and portable Ctrl-C by BuildTarget](/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md)

## Closes

- [#236](https://github.com/kixel-ai/rattle/issues/236)

## Hosts

- linux
- x86_64 - cross-proving `x86_64-windows` and `x86_64-linux` MIR targets for `//library/std`, `//compiler:proved`, and `//compiler:verdicts` runs on x86-64 Linux (does not require native Windows proving)
