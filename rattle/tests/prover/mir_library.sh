#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Round-trip a program with the real sliced standard library through both MIR exports.
source "$(dirname "$0")/steps.sh"
library=core,os,access,global,alloc,heap,std
step logic core "${logic[@]}"
proof=("${logic[@]}" --checked-logic "$work/core.logic")
below=()
linked=()
for crate in core os access global alloc heap std; do
  below+=(--contracts "library/$crate/$crate.contracts")
  linked+=("library/$crate/$crate.theorem")
done
interfaces=()
for crate in core std; do
  interfaces+=(--interface "library/$crate/$crate.rti" --codegen-interface "library/$crate/$crate.rtc")
done

# Two routines of the zlib example that build a Huffman tree. The first reads a shared slice
# twice per turn and writes a unique array. The second reads one shared array and writes two.
sed -n -e '/^const \(SYMBOL\|NONE\|MANY\): /p' -e '/^fn least(/,/^}/p' \
  -e '/^\/\/\/ The keys of the symbols that occur/,/^}/p' \
  -e '/^\/\/\/ Joins the two lightest nodes/,/^}/p' examples/zlib/blocks/src/lengths.rt |
  sed 's/types\.tokens-NEAR/288/' > "$work/app.rt"
grep -q '^fn found(counts: &\[u32\], keys: &mut \[u32; 292\])' "$work/app.rt"
grep -q '^fn join(order: &\[u32; 292\], n: usize, joins: &mut' "$work/app.rt"
cat >> "$work/app.rt" <<'END'
// Native XOR call loop with the benchmark's FFI entry replaced by a Rattle main.
#[inline(never)]
fn nothing_here(value: u64) -> u64 { value }

pub fn rattle2_call_rattle(times: u64) -> u64 {
    let mut value = 0;
    'calls: for at in 0..times {
        value = nothing_here(value ^ at);
    }
    value
}

pub fn wrapped(base: *mut u8, count: usize) -> *mut u8 {
    base.wrapping_add(count)
}

pub fn borrowed(bytes: &[u8], i: usize) -> u8
    requires { i < length bytes.now }
{
    bytes[i]
}

// The state update from the mir2llvm bench_wire_simd input generator.
pub fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(0x5851f42d4c957f2d).wrapping_add(0x14057b7ef767814f);
    *state >> 33
}

// The four successive computed offsets in core's hash/fold.rt.
pub fn read_u32(bytes: &[u8], end: usize) -> u64
    requires { (4 ≤ end) × (end ≤ length bytes.now) }
{
    bytes[end - 4] as u64
        | (bytes[end - 3] as u64) << 8
        | (bytes[end - 2] as u64) << 16
        | (bytes[end - 1] as u64) << 24
}

pub fn running(start: usize, bytes: &[u8]) -> u8 {
    let mut sum = 0;
    let mut i = start;
    'read: while i < bytes.len() {
        sum ^= bytes[i];
        i = i.wrapping_add(1);
    }
    sum
}

pub fn repeat(i: usize, bytes: &[u32], j: usize) -> u32
    requires { (i < length bytes.now) × (j < length bytes.now) }
{ bytes[i] ^ bytes[j] }

pub fn copy_word(branch: bool, x: &mut u32, y: &mut u32) {
    if branch { *x = *y; } else { *y = *x; }
}

pub fn get_last(i: usize, bytes: &mut [u8]) -> u8
    requires { i < length bytes.old }
{ bytes[i] }

pub fn mix(a: &mut [u64; 2], b: &mut [u64; 2]) { a[1] ^= b[0]; }

// Reads through shared references alongside writes through separate unique ones.
pub fn apply(x: &mut u32, key: &u32) { *x ^= *key; }

pub fn gather(bytes: &[u8], sums: &mut [u32; 4]) {
    let mut i = 0;
    'gather: while i < bytes.len() {
        let at = bytes[i] as usize % 4;
        sums[at] = sums[at].wrapping_add(1);
        i += 1;
    }
}

pub fn spill(out: &mut [u8], seed: &mut u8) {
    let mut i = 0;
    'spill: while i < out.len() {
        *seed = seed.wrapping_add(3);
        out[i] = *seed;
        i += 1;
    }
}


// Each index below is in bounds, but not by a test that still holds where the access is. A
// variable that a branch may change stays one local through the optimizer.
pub fn merged(bytes: &[u8], start: usize, sum: &mut u8) {
    let mut at = start;
    'merged: while at < bytes.len() {
        if *sum > 3 {
            at /= 2;
        }
        *sum ^= bytes[at];
        at += 5;
    }
}

// The test bounds only the first turn's index.
pub fn carried(bytes: &[u8], start: usize, sum: &mut u8) {
    let mut at = start;
    if *sum > 3 {
        at /= 2;
    }
    if at < bytes.len() {
        'carried: while at > 0 {
            *sum ^= bytes[at];
            at /= 2;
        }
    }
}

// The test bounds only the first of the two accesses.
pub fn after(bytes: &[u8], at: usize, sum: &mut u8)
    requires { at < length bytes.now }
{
    if at < bytes.len() {
        *sum ^= bytes[at];
    }
    *sum ^= bytes[at];
}

fn mixed() -> bool {
    let mut order = [NONE; 292];
    order[0] = 512;
    order[1] = 1024;
    let (mut joins, mut firsts) = ([0u32; 292], [1u16; 292]);
    join(&order, 2, &mut joins, &mut firsts);
    let mut sums = [0u32; 4];
    gather(&[1u8, 2, 5], &mut sums);
    let (mut out, mut seed) = ([0u8; 2], 1u8);
    spill(&mut out, &mut seed);
    let mut word = 5;
    apply(&mut word, &3);
    let mut keys = [0u32; 292];
    let count = found(&[5u32, 0, 7], &mut keys);
    let mut sum = 0u8;
    merged(&[1u8, 2, 4, 8, 16], 1, &mut sum);
    carried(&[1u8, 2, 4, 8, 16], 4, &mut sum);
    after(&[1u8, 2, 4, 8, 16], 3, &mut sum);
    joins[0] == 2047 && firsts[0] == 0 && sums[1] == 2 && sums[2] == 1 && out[1] == 7 && seed == 7
        && word == 6 && count == 2 && keys[0] == 2560 && keys[1] == 3586 && sum == 20
}

fn main() -> u8 {
    let mut bytes = Vec::new();
    bytes.push(2u8);
    bytes.push(19u8);
    let pair = (rattle2_call_rattle(19), bytes.len());
    let mut state = 96u64;
    let word = next(&mut state);
    let sum = running(0, bytes.as_slice());
    let packed = read_u32(&[1u8, 2, 3, 4], 4);
    if pair.0 == 19 && pair.1 == 2 && sum == 17 && word == 425756221 && packed == 0x04030201
        && mixed()
    {
        borrowed(bytes.as_slice(), 1)
    } else {
        0
    }
}
END
cat > "$work/Lib.antt" <<'END'
from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where
pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic
from Rattle.app.crate.needs use borrowed-in_bounds-bytes-goal, main-borrowed-requires-goal
pub borrowed-in_bounds-bytes {𝓁} : borrowed-in_bounds-bytes-goal {𝓁}
borrowed-in_bounds-bytes known = known.requires
pub main-borrowed-requires {𝓁} : main-borrowed-requires-goal {𝓁}
main-borrowed-requires known = grind_qf
END
cat > "$work/Invariants.antt" <<'END'
from RattleGenerated.Prelude use ThisTarget
mod invariants {𝓁} ⦃this_target : ThisTarget⦄ where
from RattleGenerated.Prelude use length, ◌<◌, ◌≤◌
from Rattle.app.crate.given {𝓁} use carried-given, found-given, join-given
abbrev pub carried : carried-given
carried = record { carried = λ now. now.at < length now.bytes.now }
abbrev pub found : found-given
found = record { symbols = λ now. (now.n ≤ now.symbol) × (now.symbol ≤ 288) }
abbrev pub join : join-given
join = record { joins = λ now. now.made ≤ 288 }
END
step bodies app "${interfaces[@]}" "$work/app.rt"
step theorem app "${proof[@]}" --antt "Lib.antt=$work/Lib.antt" \
  --antt "Invariants.antt=$work/Invariants.antt" "${below[@]}" "${interfaces[@]}" \
  --mir-metadata "$work/app.evidence" "$work/app.rt"

# The first statement taking the element address becomes a load after propagation.
# Raw wrapping arithmetic never gets this fact.
wrapped=8281094620833170807
borrowed=9970079447068295350
read_u32=14896628180831338669
running=5131305730166709357
repeat=8315611802249398123
get_last=2972903400186015305
next=3290510252816908753
copy_word=14256825359331978734
mix=15643459516294453262
after=8085147244811048678
carried=9288778662324644326
found=15476018760526925172
join=13095628012496049206
merged=6662806907618684686
apply=13239054275932115808
gather=15910647807900703099
spill=11157688190101706210
for mode in plain scalar; do
  flags=()
  index=5
  if [[ $mode == scalar ]]; then
    flags+=(--mir-opt scalarize --notes)
    index=1
  fi
  step verdict app "${proof[@]}" --mir --mir-metadata "$work/$mode.meta" "${flags[@]}" \
    --bodies "$work/app.bodies" --mir-evidence "$work/app.evidence" "${linked[@]}" "$work/app.theorem"
  grep -qx "inbounds $borrowed $index" "$work/$mode.meta"
  grep -qx "inbounds $get_last $index" "$work/$mode.meta"
  grep -qx "noalias $copy_word 1" "$work/$mode.meta"
  grep -qx "noalias $copy_word 2" "$work/$mode.meta"
  if [[ $mode == scalar ]]; then
    # Inlined arithmetic and two projected fixed arrays now qualify.
    grep -qx "noalias $next 0" "$work/$mode.meta"
    grep -qx "noalias $mix 0" "$work/$mode.meta"
    grep -qx "noalias $mix 1" "$work/$mode.meta"
    # Only the unique parameters of the routines that also read shared ones or write a slice.
    mixed="$after|$apply|$carried|$found|$gather|$join|$merged|$spill"
    diff <(printf 'noalias %s\n' "$apply 0" "$found 1" "$gather 1" "$join 2" "$join 3" "$spill 1" | sort) \
      <(grep -E "^noalias ($mixed) " "$work/$mode.meta" | sort)
    test "$(grep -c "^inbounds $found " "$work/$mode.meta")" = 2
    test "$(grep -c "^inbounds $after " "$work/$mode.meta")" = 1
    if grep -Eq "^inbounds ($carried|$merged) " "$work/$mode.meta"; then exit 1; fi
    for offset in 2 6 12 18; do
      grep -qx "inbounds $read_u32 $offset" "$work/$mode.meta"
    done
    grep -qx "inbounds $running 9" "$work/$mode.meta"
    grep -qx "inbounds $repeat 1" "$work/$mode.meta"
    grep -qx "inbounds $repeat 3" "$work/$mode.meta"
  else
    if grep -Eq "^noalias ($next|$mix) " "$work/$mode.meta"; then exit 1; fi
    for offset in 5 13 23 33; do
      grep -qx "inbounds $read_u32 $offset" "$work/$mode.meta"
    done
    grep -qx "inbounds $running 13" "$work/$mode.meta"
    grep -qx "inbounds $repeat 5" "$work/$mode.meta"
    grep -qx "inbounds $repeat 12" "$work/$mode.meta"
  fi
  if grep -q "^inbounds $wrapped " "$work/$mode.meta"; then exit 1; fi
  step interpret app --mir "$work/app.verdict"
  grep -qx 'returned 19' "$work/app.interpret"
  mv "$work/app.interpret" "$work/$mode.result"
done
cmp "$work/plain.result" "$work/scalar.result"
