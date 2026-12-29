# Native library ports

The following changes to `core`, `alloc`, `std` and their tests adapt Apache-2.0 work from other Rattle forks.
The linked commits identify the original authors and the sources of the contracts, supporting proofs and callers.
See [LICENSE](../LICENSE) and [NOTICE](../NOTICE) for the license and the notices for the underlying files.

Modified by kixel-ai in 2026. The ports use this tree's crate names, proof modules and generated contracts.
The collection proofs use one `size_hint_gives` predicate. The reader limit has an additional proof for the
ordinary and dynamic borrow implementations. The timed wait test synchronizes both threads under one mutex.
The raw parts methods expose the length and capacity bound. Use `Vec::into_parts` when a proof needs ownership
of the allocation.

## [chigwell/rattlex](https://github.com/chigwell/rattlex)

| Commit | Author | Adapted material |
| --- | --- | --- |
| [`82601e3d0b`](https://github.com/chigwell/rattlex/commit/82601e3d0b72d9cf300becf46aface331ba0f657) | Eugene Evstafev | Integer minimum and maximum values |
| [`8e83ec2c3e`](https://github.com/chigwell/rattlex/commit/8e83ec2c3e94ff79de53acd5a19610a3ba32eb86) | Eugene Evstafev | Float classification for normal and subnormal values |
| [`32fbe38f25`](https://github.com/chigwell/rattlex/commit/32fbe38f253e0934597fe219721d07a26683acd1) | Eugene Evstafev | Algebraic float operations |
| [`e6c77db3b7`](https://github.com/chigwell/rattlex/commit/e6c77db3b783838193b24b72112ec5d7aab1dce8) | Eugene Evstafev | Positive difference of floats |
| [`75c9296210`](https://github.com/chigwell/rattlex/commit/75c929621010d9a35c4117fa2289d9b8da083f0e) | Eugene Evstafev | Angle conversions |
| [`d5987d7cd8`](https://github.com/chigwell/rattlex/commit/d5987d7cd8cddf075f87f192b533e96953c8e575) | Eugene Evstafev | Unchecked float-to-integer conversion |
| [`993414e623`](https://github.com/chigwell/rattlex/commit/993414e6237d0b70faeeb6f42230e54d2b1aab71) | Eugene Evstafev | Isolating the highest and lowest set bits |
| [`beaed1d6ec`](https://github.com/chigwell/rattlex/commit/beaed1d6ecfac5bf8c142a254bba8f6a34ace0f8) | Eugene Evstafev | Slice pointer range endpoints, including zero-sized elements |
| [`290a5aa434`](https://github.com/chigwell/rattlex/commit/290a5aa434f67f870618e95287a7a945da6a42e7) | Eugene Evstafev | Preserving path bytes through dereferencing |
| [`822818d0a3`](https://github.com/chigwell/rattlex/commit/822818d0a3ba1fc2be7a87ae14333c993e4aa001) | Eugene Evstafev | Repeated polls of a pending future |
| [`976b18acb8`](https://github.com/chigwell/rattlex/commit/976b18acb8ff353728bf4e7dd820562357989ba3) | Eugene Evstafev | UTF-8 output and error reporting for a formatted character |
| [`43d57b8dc7`](https://github.com/chigwell/rattlex/commit/43d57b8dc7d8374afdb89dc0b519871e3182895c) | Eugene Evstafev | Mutable option slices and write-back |
| [`6c9ab6422e`](https://github.com/chigwell/rattlex/commit/6c9ab6422ead6c4ae2ebe93b0d41a72c27ac26bc) | Eugene Evstafev | Array iterator length, exact size hints and the iterator contract |
| [`c3b70316b9`](https://github.com/chigwell/rattlex/commit/c3b70316b9c5caad60c69fa3dbeefdf4938b2b82) | Eugene Evstafev | Borrowing a single value as a mutable array |

## [rattlelang/rattle](https://github.com/rattlelang/rattle)

| Commit | Author | Adapted material |
| --- | --- | --- |
| [`0cd84b998d`](https://github.com/rattlelang/rattle/commit/0cd84b998dac80a7df28843f508563c31bdd5055) | Rishi Jindal | Documentation of the reader limit on a `RefCell` |

## [openrattleorg/rattle](https://github.com/openrattleorg/rattle)

| Commit | Author | Adapted material |
| --- | --- | --- |
| [`91b71b13ed`](https://github.com/openrattleorg/rattle/commit/91b71b13ed9806920518775624912c1f48104ca4) | Farouk Umar | Timed condition variable waits, guard and futex proofs, and threaded tests |

## [rattle-foundation/rattle](https://github.com/rattle-foundation/rattle)

| Commit | Author | Adapted material |
| --- | --- | --- |
| [`3a30ceed05`](https://github.com/rattle-foundation/rattle/commit/3a30ceed056ee355922243e5b4dcb8fbead43c48) | AlxcBTW | Contract for the timeout flag |
| [`0a9072e678`](https://github.com/rattle-foundation/rattle/commit/0a9072e6780c2707f948b96fa27b73b2195553d8) | AlxcBTW | Shared receiver in the timeout flag contract |
| [`935f2af206`](https://github.com/rattle-foundation/rattle/commit/935f2af206757da8adfa432d11041cb2178176f1) | AlxcBTW | Tuple field name in the timeout flag contract |
| [`9791bd3d59`](https://github.com/rattle-foundation/rattle/commit/9791bd3d59ef23f7263c93b0ef8e7482f4899c59) | AlxcBTW | Neighbor loans in a vector gap and the pointer from `MaybeUninit` |
| [`06ec61183f`](https://github.com/rattle-foundation/rattle/commit/06ec61183f48a6095d3a13b89273f7b2742ff8d8) | PrivacyOnion | Vector and string raw parts |
| [`bfc1a28fd3`](https://github.com/rattle-foundation/rattle/commit/bfc1a28fd3c7b459595520a1aeaeaecfa4b8ca12) | AlxcBTW | Limits of the vector raw parts contract |
| [`1dca6e1519`](https://github.com/rattle-foundation/rattle/commit/1dca6e1519a79ea009678f078821c9ee4134751d) | PrivacyOnion | Branch contracts for `Result::or_else` and `map_or_else` |
| [`27e4b41bb5`](https://github.com/rattle-foundation/rattle/commit/27e4b41bb59e90a28a99fd760dcd0127a77570c6) | AlxcBTW | Callers of both branches of those result methods |
| [`ce4f28ba75`](https://github.com/rattle-foundation/rattle/commit/ce4f28ba756470f48aa5056eaf2271eebe5ab34c) | AlxcBTW | Inspecting successes and errors |
| [`f03562c1ea`](https://github.com/rattle-foundation/rattle/commit/f03562c1ea9fdef09ac4af766ea03f0bf3e65de4) | oxura | Discarded payloads and closures in result combinators, including drop tests |
| [`246e46a5aa`](https://github.com/rattle-foundation/rattle/commit/246e46a5aa723efedfd4a3f1a0ac8ae69ebb4ebf) | oxura | Array indexing and mutable write-back through traits |
| [`cc9c4d05f5`](https://github.com/rattle-foundation/rattle/commit/cc9c4d05f594b280807c57da5a3fa1e75449cd48) | AlxcBTW | Adding items to collections, the supporting array views, and caller proofs |
| [`dd1cd92f98`](https://github.com/rattle-foundation/rattle/commit/dd1cd92f989375ca8deba4ba503982a3f18ced0d) | AlxcBTW | Inferring the item type of a collection extension |
| [`f426570adb`](https://github.com/rattle-foundation/rattle/commit/f426570adbeff0b27049cf6223b7fbf7b95f9001) | AlxcBTW | Size hints of vector and collection iterators |
| [`704709dd9a`](https://github.com/rattle-foundation/rattle/commit/704709dd9a9e72ea73a9b656c687ff033c9b2a7d) | AlxcBTW | Cloning through `ToOwned` and parse error accessors |
| [`690d0d72d2`](https://github.com/rattle-foundation/rattle/commit/690d0d72d202b1e000c37f9d714d233f1bdbaa94) | AlxcBTW | Reading bytes, C strings and OS strings as text, including lossy decoding and capacity |
| [`4e518d995a`](https://github.com/rattle-foundation/rattle/commit/4e518d995ab4e0f4a6fc2020d0dba8f592a7fab2) | noler-projects | Strict and lossy UTF-16 decoding contracts |
| [`5703cf7e22`](https://github.com/rattle-foundation/rattle/commit/5703cf7e220154e6d5b1516f9be0cb02e2cfa715) | noler-projects | Proofs of UTF-16 decoding |
| [`b458026bf8`](https://github.com/rattle-foundation/rattle/commit/b458026bf870a4a0c466d2daa65f0cc763fa791d) | AlxcBTW | Vector indexing, path and C string views, and preservation of the UTF-8 buffer tail |
| [`928649fcee`](https://github.com/rattle-foundation/rattle/commit/928649fcee28747d6b79ac1b868c4d82a33088a3) | AlxcBTW | Character and number parsing errors, including radix and overflow cases |
| [`bb45fe474d`](https://github.com/rattle-foundation/rattle/commit/bb45fe474dd926151abf55555cfeb55232ba797f) | AlxcBTW | The character parse error accessor |
