# [M] Fix stdlib net/DNS, fs/env, and fmt::Printer/TLS/panic_any bugs

## Goal

Fix six verified runtime, data-loss, and concurrency bugs across `rattle/library/std` (zero compiler or logic changes, zero new axioms): (1) `TcpStream::connect_timeout` initiating SYN on `Duration::ZERO` and mishandling `-EINTR`, (2) four DNS wire-parser edge cases from PR `#33` (`dns/message.rt`), (3) `fs::copy` truncating same-file copies to 0 bytes, (4) `fs::remove_dir_all` unlinking open directories, (5) `env::temp_dir` returning `""` on empty `TMPDIR` and `env::current_dir` failing past 4096 bytes, and (6) `fmt::Printer` leaking stream holds on drop / underflowing `State.holds` on double `finish()`, stage-1 `HOLDS_OUTPUT`/`HOLDS_ERROR` TLS teardown aborts, and `std::panic::panic_any` silently dropping `&'static str` payloads.

Non-goals: duplicating [`/quest/m1/fix-cbpf-api-resolver-purity-and-dialect-tests.md`](/quest/m1/fix-cbpf-api-resolver-purity-and-dialect-tests.md) (`attach_reuseport_cbpf(&S)` and pure `Resolver::parse` / `index_of_name` `"."`/`".."` rejection, promoted to `m1`), [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md) (32-bit `FilterHeader`/`AttributeHeader` alignment with `rattle/logic/linux/calls/`), [`/quest/m4/typed-fd-apis-and-linear-logged-files.md`](/quest/m4/typed-fd-apis-and-linear-logged-files.md) (PR `#138`'s `BorrowedFd` migration and `remove_dir_all` `symlink_metadata` TOCTOU), [`/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md`](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) (PR `#135`), [`/quest/m4/stream-display-and-debug-into-writers.md`](/quest/m4/stream-display-and-debug-into-writers.md), or [`/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md`](/quest/m4/harden-stdlib-atomics-drain-transmute-and-unproved.md) (PR `#139`).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ consolidate all verified untracked `rattle/library/std` bug fixes into one cohesive `[M]` `m4` quest (one stdlib re-prove wave instead of eight tiny waves, excluding `HashMap::entry` whose `VacantEntry::has_room` invariant is intentional, `f32`/`f64` `min`/`max` whose signed-zero rule is documented in `Plain.antt`, and `sin6_flowinfo` / bare-IPv6 `ToSocketAddrs` which match Rust's `std::net` behavior) (rejected: filing eight separate stdlib PRs; leaving silent same-file `fs::copy` data loss and `fmt::Printer` hold-leak deadlocks unfixed).
Decided 2027-01-01 (maintainer, `/quest-plan` 35h audit): ✅ promote `attach_reuseport_cbpf(&S)` and reverting `/sys/class/net` I/O out of `Resolver::parse` (including `index_of_name` `"."`/`".."` rejection in `of_system`) into [`/quest/m1/fix-cbpf-api-resolver-purity-and-dialect-tests.md`](/quest/m1/fix-cbpf-api-resolver-purity-and-dialect-tests.md) and move 32-bit `FilterHeader`/`AttributeHeader` alignment into [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md), keeping the remaining six `rattle/library/std` fixes here.

- **1. Networking & DNS wire-parser fixes ([`rattle/library/std/src/net/socket.rt:165-184`](/rattle/library/std/src/net/socket.rt#L165-L184), [`rattle/library/std/src/net/dns/message.rt:129-147,176-229`](/rattle/library/std/src/net/dns/message.rt#L129-L229)):**
  - **`TcpStream::connect_timeout` (`socket.rt:165-184`):** Check `if timeout.is_zero() { return Err(zero_timeout()); }` **before** calling `try_connect`, and treat `-EINTR` (`INTERRUPTED`) the same as `IN_PROGRESS` (poll until writable and inspect `take_error()`), matching Linux `man 2 connect`.
  - **PR `#33` DNS wire-parser edge cases (`dns/message.rt`):**
    1. Require `target >= HEADER_BYTES` (12) in `label_at` (`message.rt:224`) so compression pointers cannot point into the 12-byte DNS header.
    2. Check `position + 2 <= message.len()` in `after_name` (`message.rt:182-184`) and validate CNAME RDATA targets via a full name walk even when CNAME is the last record.
    3. Fix the off-by-1 in `are_same_names` (`message.rt:195-209`: check `one.0.len() + 1 >= room`) so 256-byte wire names are rejected per RFC 1035.
    4. Resolve CNAME chains across the answer section regardless of record order (with a hop bound) so valid out-of-order A/AAAA + CNAME answers don't return `Outcome::Absent`.
- **2. Filesystem & environment fixes ([`rattle/library/std/src/fs/control.rt:111-126`](/rattle/library/std/src/fs/control.rt#L111-L126), [`rattle/library/std/src/fs/tree.rt:123-127`](/rattle/library/std/src/fs/tree.rt#L123-L127), [`rattle/library/std/src/env/strings.rt:150-155`](/rattle/library/std/src/env/strings.rt#L150-L155), [`rattle/library/std/src/fs/working.rt:17-27`](/rattle/library/std/src/fs/working.rt#L17-L27)):**
  - **`fs::copy` same-file truncation (`fs/control.rt:111-126`):** Open `to` without `O_TRUNC` first (or compare `(st_dev, st_ino)` via `fstat` before truncating); if source and target are the same file, return `Ok(status.len())` without wiping the file.
  - **`fs::remove_dir_all` open-fd unlink (`fs/tree.rt:123-127`):** Explicitly `drop(directory.entries)` (closing the child directory fd) before calling `remove_in(directory.parent, &directory.name, AT_REMOVEDIR)?` so NFS/FUSE/overlayfs do not hit `EBUSY` / `.nfs*` silly-renames.
  - **`env::temp_dir` & `env::current_dir` (`env/strings.rt:150-155`, `fs/working.rt:17-27`):** Fall back to `"/tmp"` when `TMPDIR` is empty (matching `home_dir()` at `strings.rt:161`), and grow a heap `Vec<u8>` on `-ERANGE` in `env::current_dir()` so paths deeper than 4096 bytes succeed.
- **3. `fmt::Printer`, `shared_stream` TLS teardown, and `panic::panic_any` ([`rattle/library/std/src/fmt/printing.rt:41-86`](/rattle/library/std/src/fmt/printing.rt#L41-L86), [`rattle/library/std/src/io/shared_stream.rt:26-31,69-115`](/rattle/library/std/src/io/shared_stream.rt#L26-L115), [`rattle/library/std/src/panic.rt:89-97`](/rattle/library/std/src/panic.rt#L89-L97)):**
  - Implement `Drop` on `fmt::Printer` to release `self.stream` if `self.has_hold` is true, set `self.has_hold = false` inside `Printer::finish()` (preventing double-`release()` underflow on `State.holds`), and fix the stale doc comment on `Printer::print()` (`printing.rt:66`).
  - Eliminate the private stage-1 `HOLDS_OUTPUT` / `HOLDS_ERROR` TLS teardown abort (`os/src/thread_local.rt:78`) by tracking owning thread identity directly on `State` (e.g., atomic thread-id / non-TLS owner token) or via a non-aborting teardown-safe TLS query so printing inside another stage-1 TLS destructor never aborts.
  - In `std::panic::panic_any` (`panic.rt:94`), fall back to `payload.downcast_ref::<&'static str>().copied()` when `downcast_ref::<String>()` is `None`, so `panic_any("boom")` preserves the message in `PanicHookInfo::payload_as_str()` and the default panic hook.
- **Verification:**
  - Add proved unit/integration tests under `rattle/tests/library/` covering every fix: `connect_timeout(..., Duration::ZERO)` returning `InvalidInput` on loopback, DNS header-pointer / truncated-CNAME / 256-byte-name / out-of-order-CNAME, `fs::copy` on same file / hard link, `TMPDIR=""`, `fmt::Printer` drop without `finish()` and double `finish()`, printing from a stage-1 TLS destructor, and `panic_any("boom")`.
  - Run `quest test --tier pr` and `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms.

## Related

- [Fix attach_reuseport_cbpf by-value footgun, restore pure Resolver::parse, and migrate #38/#118 tests off Rust dialect](/quest/m1/fix-cbpf-api-resolver-purity-and-dialect-tests.md) - promoted `m1` quest owning `attach_reuseport_cbpf(&S)` and pure `Resolver::parse` / `index_of_name` fixes

- [Replace raw-u32 fd APIs with BorrowedFd, type os::linux buffers, and separate LoggedFile](/quest/m4/typed-fd-apis-and-linear-logged-files.md) - sibling `m4` `std::os::linux` / `std::fs` quest (PR `#138`)
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - sibling `m4` `std::fmt` quest (PR `#135`)
- [Stream Display::fmt and Debug::fmt directly into any writer without String gathering](/quest/m4/stream-display-and-debug-into-writers.md) - sibling `m4` `std::fmt` quest touching `fmt/printing.rt`
- [Fix Linux syscall models, Stage-0 reference divergence, and incremental relinker bugs](/quest/m2/fix-syscall-models-reference-compiler-and-relinker.md) - companion `m2` syscall-model audit quest

## Hosts

- linux
- x86_64 - proves `//library/std` and runs `//tests/library/...` integration tests
