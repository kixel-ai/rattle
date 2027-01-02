# [S] Model Landlock ABI version query (LANDLOCK_CREATE_RULESET_VERSION) in std::os::linux

## Goal

Model `landlock_create_ruleset_version` (`attr = NULL`, `size = 0`, `flags = LANDLOCK_CREATE_RULESET_VERSION`) as a dedicated non-descriptor syscall entry over `x86-user`'s already-modeled non-`onFds` row ([`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:834`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L834)), extending PR `#37`'s `wants_special` dispatch, keeping it out of [`rattle/logic/linux/descriptors/src/Table.antt:36-41`](/rattle/logic/linux/descriptors/src/Table.antt#L36-L41) (`is_like_openat`) so [`Grants.antt:660-661`](/rattle/compiler/backend/refinement/linux/lemmas/Follows/Transfers/Grants.antt#L660-L661) proves `returns_one asked ≡ false`, and exposing a typed `std::os::linux::landlock_abi_version() -> io::Result<u32>` wrapper with zero `x86-model` changes and zero new axioms.

Non-goals: modifying `x86-model` (both `landlock_create_ruleset` rows are already modeled at [`Rows.antt:832-834`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L832-L834)), broadening the existing fd-returning `"landlock_create_ruleset"` entry's `may_pass` to accept `flags = 1` (which would unsoundly treat the returned ABI version integer as a newly allocated file descriptor in `Table.antt`), or adding a higher-level Landlock policy builder beyond the ABI version query.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#244`): ✅ add a dedicated non-descriptor `"landlock_create_ruleset_version"` syscall entry over `x86-user`'s existing non-`onFds` row (`Rows.antt:834`) sequenced right after PR `#37` (`quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md`) so it reuses PR `#37`'s generalized `wants_special` dispatch and regenerated `linux.rt`/`Wrappers.antt` (alternatives: broadening `"landlock_create_ruleset"`'s `may_pass` to accept `flags = 1` rejected as unsound because `"landlock_create_ruleset"` is unconditionally in `Table.antt:is_like_openat`; fixing inline before PR `#37` lands rejected due to direct merge conflicts across `SystemCalls.antt`, `Calls.antt`, `linux.rt`, `Wrappers.antt`, and `SysCalls.antt`).

- **1. Grounding in `x86-model` and `rattle/logic/linux` (zero `x86-model` edits):**
  - [`x86-model/x86-user/antt/X86User/Linux/External/Rows.antt:832-834`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L832-L834) already models both `landlock_create_ruleset` rows:
    - Row 1 (`L832-L833`): `onFds (lockless landlock_create_ruleset small [ inSized 1, long, const 0 ]) (returns none other yes)` (returns a ruleset fd when `flags == 0`).
    - Row 2 (`L834`): `lockless landlock_create_ruleset small [ inSized 1, long, int ]` (non-`onFds`, so `FdUse` falls through to [`Grants.antt:660-661`](/rattle/compiler/backend/refinement/linux/lemmas/Follows/Transfers/Grants.antt#L660-L661), proving `returns_one asked ≡ false × ((reply : SyscallReply) → shown_by reply asked ≡ [])`).
  - Today [`rattle/logic/linux/calls/src/SystemCalls.antt:106`](/rattle/logic/linux/calls/src/SystemCalls.antt#L106) and [`rattle/logic/linux/signatures/src/Signatures.antt:89`](/rattle/logic/linux/signatures/src/Signatures.antt#L89) restrict `Sysno.landlock_create_ruleset` to `flags == 0`, while [`rattle/logic/linux/descriptors/src/Table.antt:36-41`](/rattle/logic/linux/descriptors/src/Table.antt#L36-L41) unconditionally includes `"landlock_create_ruleset"` in `is_like_openat`.
  - Because `attr` (`inSized 1`) precedes `flags`, `command_place` ([`Calls.antt:535-554`](/rattle/logic/linux/calls/src/Calls.antt#L535-L554)) cannot select on `flags`; extending PR `#37`'s `wants_special` + `sample` dispatch is the idiomatic mechanism and preserves [`EveryCommand.antt:44`](/rattle/logic/linux/host/tests/src/EveryCommand.antt#L44).

- **2. Admit `"landlock_create_ruleset_version"` in `rattle/logic/linux/` and backend refinement:**
  - Add `"landlock_create_ruleset_version"` (`Sysno.landlock_create_ruleset`, special/tested variant) **before** `"landlock_create_ruleset"` in [`rattle/logic/linux/calls/src/Calls.antt:144`](/rattle/logic/linux/calls/src/Calls.antt#L144).
  - In [`rattle/logic/linux/calls/src/SystemCalls.antt`](/rattle/logic/linux/calls/src/SystemCalls.antt):
    - Set `sample ("landlock_create_ruleset_version", _) = [ 0, 0, 1 ]` so row selection picks [`Rows.antt:834`](/x86-model/x86-user/antt/X86User/Linux/External/Rows.antt#L834) (non-`onFds`).
    - Extend PR `#37`'s `wants_special` (generalized from `lacks_address` at [`SystemCalls.antt:372-382`](/rattle/logic/linux/calls/src/SystemCalls.antt#L372-L382)) so `Sysno.landlock_create_ruleset` with `flags == 1` dispatches to `"landlock_create_ruleset_version"` while `flags == 0` continues dispatching to `"landlock_create_ruleset"`.
    - Restrict `may_pass` for `"landlock_create_ruleset_version"` (and mirror in [`rattle/logic/linux/signatures/src/Signatures.antt`](/rattle/logic/linux/signatures/src/Signatures.antt#L89)) to `has_attr == 0 && size == 0 && flags == 1` (`LANDLOCK_CREATE_RULESET_VERSION`), matching Linux `landlock_create_ruleset(2)`.
  - Keep `"landlock_create_ruleset_version"` **out** of `is_like_openat` in [`rattle/logic/linux/descriptors/src/Table.antt:36-41`](/rattle/logic/linux/descriptors/src/Table.antt#L36-L41) so `Grants.antt:660-661` mechanically proves `returns_one asked ≡ false` and `shown_by reply asked ≡ []`.
  - Update the corresponding refinement dispatch proofs in `rattle/compiler/backend/refinement/linux/` (`Operands.antt`, `Executable.antt`, `Filters.antt`, `Rows.antt`) and confirm `one_suffices` accommodates the additional row (PR `#37` raises the budget to 360 rows).
  - Regenerate [`rattle/logic/guarantees/src/SysCalls.antt`](/rattle/logic/guarantees/src/SysCalls.antt), [`rattle/compiler/backend/runtime/src/calls.rt`](/rattle/compiler/backend/runtime/src/calls.rt), [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt), and `Wrappers.antt` via [`rattle/logic/linux/generate.sh`](/rattle/logic/linux/generate.sh) and [`rattle/library/std/generate-linux.sh`](/rattle/library/std/generate-linux.sh) (note `Rows.antt:834` has parameter shape `[ inSized 1, long, int ]`, matching `landlock_create_ruleset` at [`linux.rt:1998-2013`](/rattle/library/std/src/os/linux.rt#L1998-L2013), so `generate-linux.sh` handles it automatically).

- **3. Expose typed `std::os::linux::landlock_abi_version()` and tighten `Allows.antt`:**
  - Add `pub fn landlock_abi_version() -> io::Result<u32>` under `rattle/library/std/src/os/linux/` (calling `landlock_create_ruleset_version(None, 0, 1)`, decoding non-negative answers into `Ok(abi as u32)`, and propagating `ENOSYS`/`EOPNOTSUPP`/`EINVAL` as `Err(io::Error)` without creating or returning any `OwnedFd`).
  - Add the narrowest allowance entry (`only_calls_named [ "landlock_create_ruleset_version" ]` or `fallible_calls_named` if dropping `io::Error`) in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt).

- **4. Tests & verification:**
  - Add negative and positive host-logic checks in [`rattle/logic/linux/host/tests/src/EveryTest.antt:78`](/rattle/logic/linux/host/tests/src/EveryTest.antt#L78) and descriptor-table tests proving that `"landlock_create_ruleset_version"` requires `(None, 0, 1)`, rejects `(Some(_), _, 1)` / `(None, 8, 1)` / `(None, 0, 2)`, and never adds the returned ABI version integer to the live descriptor set.
  - Add a native Linux integration test calling `std::os::linux::landlock_abi_version()` (accepting `Ok(v)` with `v >= 1` or `Err` with `ENOSYS`/`EOPNOTSUPP` on kernels with Landlock disabled) and verifying the returned integer is not treated as an open fd.
  - Run `quest test --tier pr` and `quest test --tier gate` (building 1-stage `build/rattle-dev` and proving `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, `//compiler:verdicts`, and `//logic/...` with zero new axioms or `unproved` modules).

## Closes

- [#244](https://github.com/kixel-ai/rattle/issues/244)

## Required

- [Expose already-modeled Linux QUIC/TCP sockopts, sched_setaffinity, and AF_NETLINK](/quest/m1/linux-quic-tcp-sockopts-affinity-netlink.md) - PR `#37` introduces `wants_special` dispatch in `SystemCalls.antt`, bumps backend row limits, and regenerates `Calls.antt`, `linux.rt`, `Wrappers.antt`, and `SysCalls.antt`

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev`, proves `logic/linux` + `//library/std` + `//compiler:proved` + `//compiler:verdicts`, and runs native Landlock ABI query tests
