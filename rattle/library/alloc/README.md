# alloc

`Vec`, `Box` and `collections::VecDeque`, for code that has no `std`. Such a crate lists `//library/alloc` in its `deps` and imports them, since this crate has no prelude. `std` reexports `Vec` and `Box` and supplies its own ring-buffer deque.

```rattle
let mut numbers = Vec::new_in(&*arena);
let Ok(()) = numbers.try_push(7) else { return };
```

A `try_` method gives an error when its allocator is full, and any other aborts. With `Vec`'s and `Box`'s, code can prove that it never aborts for lack of heap, as `tests/programs/allowing/fallible` does. `Vec`'s `try_push`, `try_insert`, `try_extend_from_slice`, `try_extend_from_copies` and `try_resize` are additions, as are `Box`'s `try_clone` and `try_clone_in` and `String`'s `try_push` and `try_push_str`. `Vec::new_in` may still abort by contract. [An `arena`](../arena/README.md) can start from a block that it is given.

`Vec::try_zeroed(len)` and `Vec::try_one_zeroed()` obtain storage before calling `Zeroable::zeroed` for each element. They return `AllocError` if the buffer cannot be allocated. In a crate limited to `fallible_allocations`, the scalar constructor must also stay within that limit.

`collections::VecDeque<T, A>` stores its elements in a `Vec<T, A>`, so pushing or popping at the front moves the remaining elements. Use `try_with_capacity_in` to choose an allocator. The [deque in std](../std/README.md) uses a ring buffer. Both deques keep their elements in order if `try_reserve` or `try_reserve_exact` fails, and `try_push_front` and `try_push_back` return the original element on failure. [A downstream program](../../tests/programs/allowing/fallible_collections) exercises these methods with heap aborts forbidden.

`Global` has no default here, so a program that reaches it marks a static `#[global_allocator]`.

## Lemmas

The files in `specs/Lemmas/`, for other crates' proofs.

| File | What it has |
|---|---|
| `Allocators` | The proofs of the functions that `global_allocator!` writes, for any allocator |
| `Blocks` | What an owner of heap memory may know of the right to free it |
| `Boxed` | Dropping a `Box<T>` ends and panics just as dropping its value does, since `Global` is total |
| `Buffers` | A vector's buffer, for code that has taken the vector apart |
| `Clearing` | A loop that drops a list's elements from the front |
| `Collecting` | A `default_tactic` for code that collects, extends or counts |
| `Draining` | A drain has as many items as it has left |
| `EmptyVec` | A vector or a block of slots in a static starts with no room |
| `Global` | `Global` always ends and never panics, so a vector's clauses about its allocator ask nothing of it |
| `Lists` | Lists of models, and what a clause sees of them |
| `Objects` | A boxed trait object is one of the logic's pointers |
| `Rules` | What the tactic needs to know of lists, for the methods that cut, join or filter vectors |
| `ScalarDrops` | The drop of an `Atomic` or an `UnsafeCell` of a scalar, as a derived `Drop` calls it |
| `Threadless` | For the goals of `Send` and `Sync`: one lemma for each formula that is shut or defined by cases |
