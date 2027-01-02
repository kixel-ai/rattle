# [M] Add confined dirfd-relative std::fs::Directory capability API

## Goal

Add a public, capability-safe `std::fs::Directory` over `OwnedFd` / `BorrowedFd<'_>` / `&RefCStr<'_>` in `library/std` (post-PR `#138`, zero compiler/logic edits and zero `rattle/build/rattle` rebuild) providing confined, dirfd-relative `open_file`/`open_dir` (`openat2` with `RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS`, failing closed on `ENOSYS`), single-component-validated `create_dir`/`hard_link`/`rename`/`remove_file`/`remove_dir` (preventing `/` and `..` dirfd escapes), `sync_all`, `lock`/`try_lock`/`unlock`, `read_dir` plus a zero-alloc `d_type`-preserving `Entries<'a>` iterator over `getdents64`, and tight `only_calls_named`/`fallible_calls_named` allowances in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) with zero new axioms.

Non-goals: modifying `rattle/logic/linux/`, `x86-model`, or the compiler (all underlying Linux syscalls—`openat`, `openat2`, `mkdirat`, `renameat`, `renameat2`, `unlinkat`, `linkat`, `getdents64`, `flock`, `fsync`, `fdatasync`—are already vetted and wrapped in [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt)), duplicating `File::lock`/`File::try_lock`/`File::unlock` (already on `main` at [`rattle/library/std/src/fs/control.rt:71-98`](/rattle/library/std/src/fs/control.rt#L71-L98)) or `DirEntry::file_type()` (already `d_type`-preserving at [`rattle/library/std/src/fs/directory.rt:183-191`](/rattle/library/std/src/fs/directory.rt#L183-L191)), bloating PR `#138` (`typed-fd-apis-and-linear-logged-files.md`), or falling back silently to unconfined `AT_FDCWD` opens when `openat2` returns `ENOSYS`.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#245`): ✅ plan as a pure `library/std` `[M]` `m4` quest sequenced directly after PR `#138` (`quest/m4/typed-fd-apis-and-linear-logged-files.md`) so `Directory` builds natively on PR `#138`'s `OwnedFd`/`BorrowedFd<'_>`, `&RefCStr<'_>`, explicit `.close()`, and `openat2` regular-file foundation with zero compiler rebuild (alternatives: folding into PR `#138` rejected as bloating an already-in-flight 14+-file `[M]` PR into `[L]`/`[XL]`; landing before PR `#138` rejected due to direct conflicts across `fs.rt`, `fs/directory.rt`, `fs/control.rt`, `os/linux/fs.rt`, and `Allows.antt` and designing around bare `u32` fds; leaving callers on raw `std::os::linux` rejected because every Landlock storage engine would hand-roll `getdents64` parsing, `O_NOCTTY`/`O_CLOEXEC`/`O_DIRECTORY` flags, and `openat2` struct encoding).

- **1. Factual grounding on `main` (zero `logic/linux` changes):**
  - All required syscalls are already proved in [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt): `openat`, `openat2`, `mkdirat`, `renameat`, `renameat2`, `unlinkat`, `linkat`, `getdents64`, `flock`, `fsync`, and `fdatasync`.
  - Note two items from `#245` already exist on `main`: `File::{lock, lock_shared, try_lock, try_lock_shared, unlock}` ([`rattle/library/std/src/fs/control.rt:71-105`](/rattle/library/std/src/fs/control.rt#L71-L105)) and `d_type`-preserving `DirEntry::file_type()` ([`rattle/library/std/src/fs/directory.rt:183-191`](/rattle/library/std/src/fs/directory.rt#L183-L191)).
  - The actual gaps are: (a) `Directory` at [`fs/directory.rt:48`](/rattle/library/std/src/fs/directory.rt#L48) is private and path-based `hard_link`/`rename`/`remove`/`create_dir` hardcode `AT_FDCWD` ([`fs/links.rt:32-35`](/rattle/library/std/src/fs/links.rt#L32-L35), [`fs/rename.rt:68-72`](/rattle/library/std/src/fs/rename.rt#L68-L72), [`fs/remove.rt:84-87`](/rattle/library/std/src/fs/remove.rt#L84-L87), [`fs/create.rt:45-48`](/rattle/library/std/src/fs/create.rt#L45-L48)); (b) `Names::next` ([`fs/directory.rt:233-237`](/rattle/library/std/src/fs/directory.rt#L233-L237)) paired with `Logged::read_entries` ([`fs/logged.rt:161-171`](/rattle/library/std/src/fs/logged.rt#L161-L171)) discards `d_type`; and (c) path-taking `std::fs` wrappers allocate via `fs::path::Terminated`, forcing `calls_named` instead of `only_calls_named`/`fallible_calls_named` ([`Allows.antt:245-297`](/rattle/library/std/specs/Allows.antt#L245-L297)).

- **2. Public `std::fs::Directory` capability & dirfd-relative operations (`rattle/library/std/src/fs/`):**
  - Expose `pub struct Directory` wrapping `OwnedFd` (opened with `O_DIRECTORY | O_CLOEXEC | O_NOCTTY`, implementing `AsFd`, `Drop`, and explicit `close(self) -> io::Result<()>` to surface close errors).
  - Confined opening via `openat2`:
    - `Directory::open_file(&self, name: &RefCStr<'_>, options: ...)` and `Directory::open_dir(&self, name: &RefCStr<'_>)` using `openat2` with `RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS` (plus opt-in `RESOLVE_NO_SYMLINKS` and PR `#138`'s regular-file `fstat` guard where applicable).
    - Fail closed on `ENOSYS` / `EPERM` — **never** fall back silently to unconfined `openat` / `AT_FDCWD`.
  - Single-component-validated mutating dirfd operations (taking `&RefCStr<'_>` for zero heap allocation):
    - Because Linux `mkdirat`, `linkat`, `renameat`/`renameat2`, and `unlinkat` do **not** support `RESOLVE_BENEATH`, passing `"/etc/foo"` or `"../bar"` ignores or escapes the dirfd. Mechanically validate single-component relative names (rejecting empty, `"."`, `".."`, and any `'/'` byte with `Err(InvalidInput)`) before invoking any of them!
    - Expose `create_dir`, `hard_link(&self, src_name, target_dir: &Directory, dst_name)` (preserving `EEXIST` for `put_if_absent` semantics without `AT_FDCWD`), `rename(&self, src_name, target_dir: &Directory, dst_name)` (plus `RENAME_NOREPLACE` / `rename_if_absent` via `renameat2`), `remove_file` (`unlinkat(..., 0)`), and `remove_dir` (`unlinkat(..., AT_REMOVEDIR)`).
  - Directory durability and advisory locking:
    - `Directory::sync_all(&self) -> io::Result<()>` (`fsync` on the dirfd).
    - `Directory::lock(&self)`, `lock_shared(&self)`, `try_lock(&self) -> Result<(), TryLockError>`, `try_lock_shared(&self)`, and `unlock(&self)` via `flock`, explicitly documenting per-open-file-description advisory semantics across `dup`/close.

- **3. `Directory::read_dir` and zero-alloc `d_type`-preserving `Entries<'a>` iterator:**
  - Expose `Directory::read_dir(&self) -> io::Result<DirectoryEntries>` by opening a **fresh** open file description of `"."` relative to `self`'s dirfd via `openat2(self.as_fd(), ".", O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOCTTY, RESOLVE_BENEATH)`—**explicitly NOT via `dup` or `try_clone`**, because duplicated fds share the underlying directory read offset and would cause repeated or concurrent `read_dir()` calls on the same `Directory` to return empty or skip entries.
  - Return a dedicated `DirectoryEntry` type from `DirectoryEntries` **without** a `path()` method (exposing `file_name() -> &OsStr`, `file_type() -> io::Result<FileType>`, and `ino() -> u64`, rather than reusing `ReadDir`/`DirEntry` with an empty base path whose `DirEntry::path()` would return a bare filename that `File::open` would resolve against the process working directory).
  - Also expose `Directory::read_entries(&self, buffer: &mut [u8]) -> io::Result<usize>` over `getdents64` and a zero-allocation `pub struct Entries<'a>` iterator over a caller-provided `getdents64` byte buffer yielding `(&'a [u8], Option<FileType>)` (preserving `d_type` while mapping `DT_UNKNOWN` to `None` so callers know when a `newfstatat(..., AT_SYMLINK_NOFOLLOW)` fallback is required), complementing `Names<'a>` ([`fs/directory.rt:220-238`](/rattle/library/std/src/fs/directory.rt#L220-L238)) without breaking existing callers.

- **4. Confined `Allows.antt` entries & verification (zero compiler rebuild):**
  - Because `Directory` methods take `&RefCStr<'_>` and caller-owned buffers without `fs::path::Terminated` heap allocation, give every non-allocating `Directory` method and `Entries` iterator exact `only_calls_named` / `fallible_calls_named` (and `no_more` for `Entries::next` / name validation) entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) (coordinating with [`/quest/m2/tighten-std-allows-calls-named.md`](/quest/m2/tighten-std-allows-calls-named.md)).
  - Add proved unit and native Linux integration tests covering:
    - Escape refusal on `open_file`/`open_dir` for `".."`, `"../escape"`, `"/abs"`, and symlink traversal (`RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS`), while confirming confined nested relative paths (e.g., `"a/b"`) succeed when inside the directory.
    - Single-component refusal on mutating ops (`create_dir`, `hard_link`, `rename`, `remove_file`, `remove_dir`) for `""`, `"."`, `".."`, `"../escape"`, `"/abs"`, and `"a/b"`.
    - Repeated and concurrent `Directory::read_dir()` calls on the same `Directory` handle each yielding the full entry set independently (verifying fresh open-file-description offsets).
    - `hard_link` `put_if_absent` returning `EEXIST`, atomic `rename` across two `&Directory` caps, `Directory::sync_all()`, and `Directory::try_lock` returning `WouldBlock` while another handle holds the lock and succeeding after `close()`/`drop`.
    - `Entries<'a>` preserving `d_type` (regular file, directory, symlink) and returning `None` on `DT_UNKNOWN` with zero heap allocations.
    - Allowance compilation tests under `rattle/tests/programs/allowing/` confirming `Directory` operations prove under `only_calls_named` / `fallible_calls_named`.
  - Run `quest test --tier pr` (reuses `main`'s cached `build/rattle` for `library/std`-only changes) and prove `//library/std`, `//compiler:proved`, `//compiler:verdicts`, and `//tests/programs/allowing/...` with zero new axioms or `unproved` modules.

## Closes

- [#245](https://github.com/kixel-ai/rattle/issues/245)

## Required

- [Replace raw-u32 fd APIs with BorrowedFd, type os::linux buffers, and separate LoggedFile](/quest/m4/typed-fd-apis-and-linear-logged-files.md) - PR `#138` introduces `BorrowedFd<'_>`, `&RefCStr<'_>`, explicit `.close()`, and `openat2` regular-file helpers across `fs.rt`, `fs/directory.rt`, `fs/control.rt`, and `os/linux/fs.rt`

## Related

- [Tighten std specs/Allows.antt calls_named entries to only_calls_named and fallible_calls_named](/quest/m2/tighten-std-allows-calls-named.md) - sibling `Allows.antt` tightening quest for `std::fs`
- [Fix stdlib net/DNS, fs/env, fmt::Printer/TLS/panic_any, and cBPF socket bugs](/quest/m4/fix-std-net-fs-fmt-env-and-cbpf-bugs.md) - sibling `m4` quest touching `fs/control.rt` and `fs/tree.rt`

## Hosts

- linux
- x86_64 - proves `//library/std` and `//tests/programs/allowing/...` using cached `build/rattle` and runs native Linux dirfd confinement tests
