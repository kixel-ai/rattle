# access

Safe, initialized thread locals built over [`os::thread_local`](../os/README.md). `std`'s `thread_local!` builds on this crate; code that needs total destructors (such as custom allocators or thread-local buffers) uses `access::thread_local!` directly.

## Macros

- **`access::thread_local!`** declares one or more thread locals with an initializer expression and a safe `replace(new) -> old` method on the generated `LocalKey` constant.
  - Because a macro cannot write a contract into another crate, `replace` is total only inside a crate marked `#![total]`. Declare a thread local in a `#![total]` crate if a destructor calls it.
  - By default the destructor runs before `std::alloc::Global`. Use `#[uses(POOL)]` to run before `POOL` too. Runtime slots that cannot depend on the allocator use `#[uses_only()]` or give an exact list in `#[uses_only(A, B)]`. Its own destructor may take a `Mutex` only at level 0 unless the crate writes an explicit `MayLockAtExit` accessor.
  - Each declaration generates a `drop_at_exit` proof goal showing that dropping the value terminates and never panics.
  - Each thread local creates a module of its own name, so paths in its type or `#[uses(...)]` cannot start with `super`.
- **`access::lent_local!`** generates the proved `access`/`lend` backing used by `std`'s `thread_local!` macro (whose `with`/`try_with` methods are partial).

## Proofs

The proofs for the generated accessors live in `specs/` rather than `os/specs/`, because they name `os`'s contracts.
