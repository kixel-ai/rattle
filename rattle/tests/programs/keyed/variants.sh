# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Sourced by ../variants.sh.

check_keyed() {
    local pairs=keyed/pairs/src/lib.rt app=keyed/app/src/main.rt bank=keyed/bank/src/main.rt

    edit $pairs 'Pair { low: b, high: a, note }' 'Pair { low: a, high: b, note }'
    fails keyed/app 'building a value that lacks its invariant' Pair-K-V-new

    edit $pairs 'if self.high.key() <= high.key() {' 'if high.key() <= self.high.key() {'
    fails keyed/app 'a write that breaks it' Pair-K-V-raise

    edit $app 'it.pair.raise(it.cached.key());' 'it.pair.high = it.cached.key();'
    fails keyed/app "a client's write that breaks it" invariant_of

    edit $app 'sorted::<pairs::Descending>' 'sorted::<u8>'
    fails keyed/app "relying on another impl's order" descending

    edit $pairs 'use core::hash::Hash;' 'use core::hash::Hash; pub mod other { pub trait Key {} } #[keyed_by(Key)] pub struct Both<K: other::Key + Key> { it: K, ghost small: { K-Key.key_of it < 10 } }'
    fails keyed/app 'two bounds with one name' 'pub struct Both'

    edit $pairs 'let seed = builder.build().key();' 'let seed = 5;'
    fails keyed/app 'guessing the member of a bound with an associated type' Seeded-B-new

    edit $bank 'bank.right += 1;' ''
    fails keyed/bank 'losing a coin under the lock' pay

    edit keyed/bank/proofs/Invariants.antt 'total = 3' 'total = 0'
    fails keyed/bank "picking the impl's own total" run-requires

    edit keyed/bank/proofs/Invariants.antt 'total = 5' 'total = 3'
    fails keyed/bank "picking another call's total" run-2-requires

    edit $bank 'fn main()' 'fn leak(total: u8) -> Bank<Brand> { open::<Brand>(total) } fn main()'
    fails keyed/bank 'a value that leaves its pick' 'is keyed by'

    local channel=keyed/in_order/src/channel.rt

    edit $channel 'state.queue.push_back(message);' ''
    fails keyed/in_order 'dropping a message' Sender-T-K-send invariant_of-state

    edit $channel push_back push_front
    fails keyed/in_order 'reordering messages' Sender-T-K-send invariant_of-state

    local swap='if state.queue.len() == 0 { std::mem::swap(&mut state.sent, &mut state.received); }'
    edit keyed/channel/src/lib.rt '|state| state.queue.len()' "|state| { $swap state.queue.len() }"
    fails keyed/channel "changing a mutex's key" wait_while_holding keeps_key

    edit keyed/counting/src/main.rt 'sender.send(1);' 'sender.send(2);'
    fails keyed/counting 'sending out of order' send-2-requires

    local early='abbrev pub early {𝓁} : given.early-given {𝓁}
early = record {
  all-whole-ghosts = record { value = number 4 };
  split_off-share-ghosts = record { amount = quarter };
  update-ghosts = record { value = number 5 };
}'
    edit keyed/algebras/src/main.rt 'fn main()' \
        'fn early() { let mut whole: Element<Frac> = Element::all(); let share = whole.split_off(); whole.update(); let _ = share; } fn main()'
    edit keyed/algebras/proofs/Invariants.antt 'abbrev pub growing' "$early"$'\n\nabbrev pub growing'
    fails keyed/algebras 'changing a value that another share has' early update-requires

    edit keyed/algebras/src/main.rt 'map.fix_key(&mut other);' ''
    fails keyed/algebras 'copying an entry that has one owner' mapping duplicate-copy-requires

    edit keyed/tally/src/main.rt 'wrapping_add(1)' 'wrapping_add(2)'
    fails keyed/tally 'counting what no share has' closure-1-FnOnce-call_once

    edit keyed/tally/src/main.rt 'left.merge(right);' ''
    fails keyed/tally 'a count that a missing share could have raised' count_on_two_threads

    edit keyed/consensus/src/main.rt 'return Learned { value, witness: self.state.duplicate() };' ''
    fails keyed/consensus 'deciding twice' propose shoot-requires

    edit keyed/consensus/src/main.rt 'let learned = guard.with(|decision| decision.propose(mine));' \
        'let learned = guard.with(|decision| decision.propose(mine)); decision.lock().unlock();'
    fails keyed/consensus 'taking a lock that its thread holds' lock-ends 'in order of falling level'

    edit keyed/consensus/src/main.rt 'guard.with(|decision| decision.propose(mine))' \
        'guard.with(|decision| { loop {} decision.propose(mine) })'
    fails keyed/consensus 'work under the lock that never ends' closure
}
