# [M] Add proved Windows overlapped IOCP and ReadDirectoryChangesW wrappers

## Goal

Extend `rattle/logic/windows/` and `std::os::windows` with proved asynchronous overlapped I/O Completion Port (IOCP) primitives (`CreateIoCompletionPort`, `GetQueuedCompletionStatusEx`, overlapped `WSASendMsg`/`WSARecvMsg`, `CancelIoEx`, and completion wakeup via `PostQueuedCompletionStatus`) plus `ReadDirectoryChangesW` certificate/config watching, directly reusing the asynchronous in-flight buffer-ownership and cancellation separation-logic model established by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md), with zero changes to `x86-model/` or `rattle/compiler/backend` and zero new axioms, completing `#252`.

Non-goals: inventing a second ad-hoc asynchronous buffer-ownership proof incompatible with [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md), building an opinionated cross-platform async executor inside `std`, modifying `x86-model/` or adding native Windows codegen in `rattle/compiler/backend`, or running native Windows proving (cross-proving `x86_64-windows` MIR *on Linux* does not violate [`quest/README.md`](/quest/README.md)'s non-goal of native Windows proving).

## Plan

Decided 2027-01-01 (maintainer, `/quest-import` `#236`/`#241`/`#252`): ✅ stage Windows overlapped IOCP and `ReadDirectoryChangesW` after [`/quest/m4/windows-sync-winsock2-and-udp-offload.md`](/quest/m4/windows-sync-winsock2-and-udp-offload.md), [`/quest/m4/darwin-kqueue-and-bsd-udp-metadata.md`](/quest/m4/darwin-kqueue-and-bsd-udp-metadata.md), and [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md) so overlapped Windows operations reuse the settled MIR async in-flight buffer-loan & cancellation model rather than duplicating or fighting it, and close `#252` only once all three OS networking quests are done (rejected: blocking synchronous Winsock2 and Darwin `kqueue` behind IOCP; closing `#252` while Darwin `kqueue` is still open; designing a separate Windows-only async memory-loan semantics before `io_uring`'s shared-memory/async gate settles).

- **1. Reuse `io_uring`'s async in-flight buffer-ownership & cancellation model in `rattle/logic/windows/`:**
  - Unlike synchronous `WSAPoll` / non-overlapped `WSASendMsg`, overlapped Winsock2 (`WSASendMsg`/`WSARecvMsg` with non-null `OVERLAPPED`) and overlapped `ReadDirectoryChangesW` lend both the `OVERLAPPED` control block and all referenced payload/`WSAMSG`/`WSABUF`/`cmsg`/change-notification byte buffers to the Windows kernel **across syscall return** whenever the call succeeds synchronously with queued completion or returns `WSA_IO_PENDING` / `ERROR_IO_PENDING`, until a matching completion packet is dequeued via `GetQueuedCompletionStatusEx` (even after `CancelIoEx` returns, because cancellation is asynchronous and the kernel still owns the `OVERLAPPED` and buffers until the `ERROR_OPERATION_ABORTED` completion arrives!).
  - **Immediate submission failure (no completion queued):** Whenever `WSASendMsg`, `WSARecvMsg`, or `ReadDirectoryChangesW` fails immediately with any error other than `WSA_IO_PENDING` / `ERROR_IO_PENDING` (such as `WSAENOTSOCK`, `WSAEINVAL`, or `ERROR_INVALID_HANDLE`), Windows queues **no** IOCP completion packet; the MIR model and safe wrappers must immediately return exclusive ownership of the `OVERLAPPED` block and all buffers to the caller so teardown never hangs waiting for a nonexistent completion.
  - Extend `rattle/logic/windows/` (established by [`/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md`](/quest/m2/cross-platform-std-env-and-portable-ctrl-c.md) and [`/quest/m4/windows-sync-winsock2-and-udp-offload.md`](/quest/m4/windows-sync-winsock2-and-udp-offload.md)) using the exact MIR asynchronous buffer-loan, completion, and cancellation primitives introduced by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md):
    - `create_io_completion_port` (creating an `OwnedHandle` IOCP and associating an `OwnedSocket` / `OwnedHandle` with a typed completion key).
    - `post_queued_completion_status` (user-triggered reactor wakeups analogous to Linux `eventfd` / Darwin `EVFILT_USER`, transferring no kernel-loaned buffer).
    - `get_queued_completion_status_ex` (reaping a batch of `OVERLAPPED_ENTRY` completions and reclaiming exclusive userspace ownership of the exact `OVERLAPPED` + payload byte ranges tied to each completed operation).
    - Overlapped `wsa_send_msg_overlapped` and `wsa_recv_msg_overlapped` (handling immediate completion, `WSA_IO_PENDING` buffer loan, and immediate non-pending error returning buffer ownership at once; rejecting arbitrary `lpCompletionRoutine` APC callbacks so no hidden native callback runs on user threads).
    - `cancel_io_ex` (requesting cancellation of an in-flight `OVERLAPPED` operation without prematurely releasing buffer ownership before the completion packet is reaped).
    - `read_directory_changes_w` (opening a directory handle with `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED` and submitting an overlapped `ReadDirectoryChangesW` watch with exclusive ownership of the aligned `FILE_NOTIFY_INFORMATION` output buffer until completion/reap, or immediate buffer return on immediate failure).
  - Keep zero changes to `x86-model/` or `rattle/compiler/backend`, relying on reachability-gated [`Refusal::Unsupported`](/rattle/compiler/backend/codegen/src/error.rt#L53-L65) if any Windows IOCP syscall is reached on verified native `x86_64-linux`.

- **2. Proved `std::os::windows::iocp` wrappers (`rattle/library/std/src/os/windows/`):**
  - Expose safe, proved IOCP primitives built on `OwnedHandle` / `BorrowedHandle` / `BorrowedSocket` from [`/quest/m4/windows-sync-winsock2-and-udp-offload.md`](/quest/m4/windows-sync-winsock2-and-udp-offload.md):
    - `CompletionPort` owning an `OwnedHandle` (`new(concurrency)`, `associate_socket(&self, socket, key)`, `associate_handle(&self, handle, key)`, `post(&self, key, bytes_transferred)`, `poll(&self, entries: &mut [CompletionEntry], timeout: Option<Duration>)`).
    - Linear/owned in-flight operation tokens (`OverlappedOp<B>`) holding stable heap-pinned `OVERLAPPED` + I/O buffers whose ownership cannot be reclaimed, aliased, or freed while the kernel holds the loan — even on panic, `Drop`, or `core::mem::forget` (matching [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)'s leak-safety invariant: dropping or leaking an in-flight handle must never free storage still accessible to Windows).
    - Safe overlapped `send_msg_overlapped` / `recv_msg_overlapped` (with `WSACMSGHDR` ECN/PKTINFO/GRO metadata, returning `(Error, B)` immediately on non-pending submission failure) and `cancel_io_ex`, plus clean teardown requiring every in-flight operation to be cancelled and reaped before freeing its buffers or closing the associated socket/port.

- **3. Proved `std::os::windows::fs::DirectoryWatch` (`ReadDirectoryChangesW`):**
  - Expose a safe, proved overlapped directory-watching primitive (`open_watch_dir`, `read_changes_overlapped` returning the buffer immediately on non-pending submission error, `cancel`, and safe `FILE_NOTIFY_INFORMATION` record parsing converting UTF-16LE filenames to WTF-8/UTF-8 `OsString`/`PathBuf` with proved bounds checks on `NextEntryOffset` and `FileNameLength`) so `moq` / `kuic` TLS cert and config hot-reload work cleanly on Windows alongside Linux `inotify` and Darwin `EVFILT_VNODE`.

- **4. Companion `snek` hosted Windows shim & adversarial verification:**
  - Document the exact overlapped IOCP and `ReadDirectoryChangesW` hosted MIR syscall ABI and open/link the companion `kixel-ai/snek` issue so `mir2llvm`'s hosted Windows runtime executes real overlapped UDP/IOCP and directory-watch tests on `x86_64-windows`.
  - Add proved MIR-interpreter / mock-world tests (mirroring [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)'s adversarial tests) exercising:
    - Exclusive buffer-loan transfer on `WSA_IO_PENDING` vs immediate completion.
    - Immediate submission failure (e.g., `WSAENOTSOCK` / `ERROR_INVALID_HANDLE`), verifying exclusive ownership of the `OVERLAPPED` block and buffers returns immediately with no pending loan left to hang teardown.
    - `CancelIoEx` followed by delayed `ERROR_OPERATION_ABORTED` completion (verifying buffer ownership is NOT returned until the completion packet is reaped).
    - Forged/mismatched completion tokens (verifying a completion for operation B cannot unlock operation A's buffer).
    - Safe `Drop` / leak handling and `FILE_NOTIFY_INFORMATION` bounds/alignment edge cases (`NextEntryOffset == 0`, odd `FileNameLength`, truncated buffer).
    - Native `x86_64-linux` link refusal (`Refusal::Unsupported`) when an IOCP wrapper is reached, and unaffected ordinary Linux links.
  - Cross-prove `rattle/logic/windows/`, `//library/std`, `//compiler:proved`, and `//compiler:verdicts` on `x86_64-linux` via [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (`quest test --tier pr` and `quest test --tier gate`) with zero new axioms or `unproved` modules.

## Required

- [Add Windows Host model and proved synchronous std::os::windows Winsock2 and UDP offload wrappers](/quest/m4/windows-sync-winsock2-and-udp-offload.md)
- [Add Darwin Host model and proved std::os::darwin kqueue and BSD UDP metadata wrappers](/quest/m4/darwin-kqueue-and-bsd-udp-metadata.md)
- [Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md)

## Closes

- [#252](https://github.com/kixel-ai/rattle/issues/252)

## Hosts

- linux
- x86_64 - cross-proving `rattle/logic/windows/`, `x86_64-windows` `//library/std`, `//compiler:proved`, and `//compiler:verdicts` runs on x86-64 Linux (does not require native Windows proving; runtime IOCP/directory-watch tests run on Windows via `snek`'s `mir2llvm`)
