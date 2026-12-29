# [M] Replace raw-u32 fd APIs with BorrowedFd, type os::linux buffers, and separate LoggedFile

## Goal

Eliminate file-descriptor, buffer-length, NUL-termination, claim-tracking, and silent-close footguns in `library/std`: replace bare `u32` fd parameters in safe `std::io` and `std::os::linux` functions with `BorrowedFd<'_>`, generate fixed-size array (`&mut [u8; N]`) and `&CStr` signatures in `std::os::linux` instead of erased-`requires` raw slices, reject all negative fds (`< 0`) in `OwnedFd`/`BorrowedFd`, split linear claim-tracked `LoggedFile` (with `write_all`/`read_exact` and explicit `.close()`) from unconfined `File`, prove descriptor ownership and non-aliasing for `OwnedFd`, pipes and `std::process::Child`, and add magiclink-safe regular-file open helpers.

Non-goals: turning Rattle's core proof-erased slice/integer preconditions (`xs[i]`, `+`, `Slot`) into runtime panics, duplicating PR `#53` (`SCM_RIGHTS` / `seccomp`) or PR `#57` (`io_uring`), or adding unproved syscalls.

## Plan

Decided 2026-12-28 (afk, /quest-afk), confirmed 2026-12-29 (maintainer, `/quest-plan`): ✅ enforce fd ownership, fixed `os::linux` buffer sizes, NUL-terminated paths, and `LoggedFile` claim linearity in Rattle's type system across both proved and unproved builds—sequenced after active `m1`/`m4` `std::os::linux` PRs (`#24`, `#36`, `#37`, `#38`) land so `generate-linux.sh` and `std/src/os/linux.rt` do not thrash mid-merge (rejected: keeping bare `u32` fds and raw `&mut [u8]` slice wrappers guarded only by erased `requires`; conflating claim-tracked and unconfined `File` under one type; dropping `File::Drop` entirely for unconfined files instead of providing explicit `.close()` + linear `LoggedFile`).

- **Replace bare `u32` fds with `BorrowedFd<'_>` & reject `< 0` fds ([`rattle/library/std/src/io.rt`](/rattle/library/std/src/io.rt#L78-L153), [`vectored.rt`](/rattle/library/std/src/io/vectored.rt#L104-L239), [`messages.rt`](/rattle/library/std/src/io/messages.rt#L35-L190), [`os/fd.rt`](/rattle/library/std/src/os/fd.rt#L48-L52), [`os/fd/owned.rt`](/rattle/library/std/src/os/fd/owned.rt#L76-L81)):**
  - Change safe `std::io::{read, write, write_all, read_vectored*, write_vectored*, send_message*, receive_message*}` and safe `std::os::linux` fd wrappers to take `BorrowedFd<'_>` (moving any raw-`u32` entry points into `unsafe` / `std::os::linux::raw`), migrating the ~49 in-tree `io::*` callers.
  - Reject all negative `i32` descriptors (`descriptor < 0`, not only `descriptor == -1`) in `BorrowedFd::borrow_raw` and `OwnedFd::from_raw_fd` so `-2`, `AT_FDCWD` (`-100`), and `i32::MIN` cannot silently cast to invalid `u32` fds.
- **Prove descriptor ownership across std** ([`OwnedFd`](/rattle/library/std/src/os/fd/owned.rt), [`Child`](/rattle/library/std/src/process/child.rt), [`Command`](/rattle/library/std/src/process/command.rt)):
  - Give each live descriptor a unique owner. Prove that borrows preserve ownership, moves transfer it, and closing or dropping an owner retires only its own descriptor. Distinct descriptors may still refer to the same open file.
  - Use the [pipe contracts](/quest/m4/stdlib-io-time-pipe-signal-contracts.md) to show that a successful spawn gives `Child` a private pidfd distinct from the pipe ends. Prove that setup errors release temporary descriptors, `wait` closes attached stdin, and dropping the child closes its pidfd and only the streams it still owns. Cover a stream taken by the caller and cleanup after a failed spawn in proof tests. Keep the external runtime's close-on-exec obligations explicit.
- **Type `std::os::linux` fixed-size buffers & `&CStr` paths (`rattle/library/std/src/os/linux.rt` and its generator):**
  - Today `std::os::linux::{stat, fstat, statx, open, readlink, ...}` take unsized `&mut [u8]` / `&[u8]` guarded only by erased `requires { length buffer.old ≡ 144 }` or `is_string path.now ≡ true` — causing silent 140-byte kernel stack overflows in unproved builds and boilerplate length goals in proved callers.
  - Update the `os::linux` generator so fixed-size struct buffers take `&mut [u8; N]` (e.g., `&mut [u8; 144]` for `stat`/`fstat`) and NUL-terminated paths take `&CStr`, relegating raw-slice wrappers to `unsafe fn` in `os::linux::raw`.
- **Split linear `LoggedFile` from unconfined `File` & surface close/flush errors ([`rattle/library/std/src/fs/file.rt`](/rattle/library/std/src/fs/file.rt#L119-L315), [`fs/logged.rt`](/rattle/library/std/src/fs/logged.rt#L22-L159), [`os/fd/files.rt`](/rattle/library/std/src/os/fd/files.rt#L14-L48), [`io/buf_writer.rt`](/rattle/library/std/src/io/buf_writer.rt#L344-L368)):**
  - Today `File::try_clone` and `From<OwnedFd>` produce an unclaimed `File` whose `File.session.calls` history is vacuous while sharing the exact same type as a claimed `File`, `File`/`OwnedFd`/`Directory`/`BufWriter` `Drop` silently swallows `close`/`flush` errors (`EIO`/`ENOSPC`), and `Logged` lacks `write_all`/`read_exact` while having inconsistent empty-slice preconditions (`read`/`write` require `0 < len`, `read_at`/`write_at` allow `0`).
  - Introduce a distinct linear `LoggedFile` (no `Drop`, no unconfined `Read`/`Write`, explicit `close(self) -> io::Result<usize>` preserving the existing proved contract of [`File::close`](/rattle/library/std/src/fs/file.rt#L109-L119), complete `write_all`/`read_exact`/`write_all_at`/`read_exact_at`, and unified empty-slice contracts) for claimed IO proofs, keeping unconfined `File` with its existing `File::close(self) -> io::Result<usize>` intact and adding explicit `close(self)` / `into_inner` error-reporting paths to types that currently lack them (`OwnedFd`, `Directory`, `BufWriter`).
- **Hardened regular-file opening & vectored/UDP/fs safety cleanups ([`rattle/library/std/src/fs.rt`](/rattle/library/std/src/fs.rt#L4-L7), [`fs/tree.rt`](/rattle/library/std/src/fs/tree.rt#L120-L126), [`fs/system.rt`](/rattle/library/std/src/fs/system.rt#L52-L65), [`io/vectored.rt`](/rattle/library/std/src/io/vectored.rt#L264-L273), [`io/buf_reader.rt`](/rattle/library/std/src/io/buf_reader.rt#L384-L393), [`net/udp.rt`](/rattle/library/std/src/net/udp.rt#L77-L105)):**
  - Add a proved regular-file open helper using `openat2` (`RESOLVE_NO_MAGICLINKS | RESOLVE_BENEATH`) + post-open `fstat` regular-file verification (or `O_NOFOLLOW` + `fstat` check) to protect proved programs against `/proc/self/mem` and device-node symlinks that violate `THREAT_MODEL_DETAILS.md`'s kernel assumptions.
  - Close adjacent silent-truncation/panic/TOCTOU footguns in the same `fs`/`io`/`net` modules: remove the `symlink_metadata` TOCTOU in `remove_dir_all` (`fs/tree.rt:120`), fall back to incremental reads on `try_reserve` failure in `fs/system.rt:52-65`, stop silently discarding `buffers[1024..]` in `io/vectored.rt:264-273` (loop or return `Err(InvalidInput)`), return `Err(InvalidInput)` instead of panicking on `assert!(unread <= inside)` in `BufReader::stream_position` (`buf_reader.rt:384-393`), and expose truncation status (`MSG_TRUNC`) on `UdpSocket::recv*`.
- **Verification & bootstrap:**
  - Add unit and proof tests for: negative fd rejection (`-2`, `-100`), `BorrowedFd` type enforcement, fixed-size `os::linux::fstat`, `LoggedFile` linear close & `write_all`/`read_exact`, `File::close` error propagation, magiclink/special-file rejection, and `vectored`/`BufReader::stream_position` edge cases.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` if any compiler or logic file changes (byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Required

- [Add proven Linux UDP offload and metadata setsockopt wrappers](/quest/m1/linux-udp-offload-sockopts.md) - open PR `#24` edits `std/src/os/linux.rt`
- [Expose Linux QUIC/TCP socket options, CPU affinity and netlink route dumps in std](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - open PR `#37` edits `std/src/os/linux.rt` and `generate-linux.sh`
- [Model and expose Linux SO_ATTACH_REUSEPORT_CBPF for QUIC shard steering](/quest/m1/linux-reuseport-cbpf.md) - open PR `#38` edits `std/src/os/linux.rt` and `generate-linux.sh`

## Related

- [Expose typed Linux seccomp filter builder](/quest/m2/linux-seccomp-and-scm-rights.md) - sibling `os::linux` security API
- [Expose proven AF_UNIX SCM_RIGHTS file-descriptor passing](/quest/m2/linux-scm-rights.md) - sibling fd-passing API (`SCM_RIGHTS` builds on `messages.rt` and `OwnedFd`)
- [Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md) - sibling `os::linux` surface
- [Add narrow modeled external-child std::process::Command](https://github.com/kixel-ai/rattle/pull/36) - [deferred descriptor contracts](https://github.com/kixel-ai/rattle/pull/36#issuecomment-8190286655) for `Child` and its streams

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` and runs Linux syscall tests
