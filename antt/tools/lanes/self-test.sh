#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

# Tests lanes.sh on made-up cgroups, on run directories that other shells open and prune at the same time, and on
# stand-ins for the long steps. It builds nothing.
# shellcheck disable=SC2016,SC2031,SC2034,SC2329 # it gives scripts to other shells, and puts functions in place of commands
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d)
# (the shells that a failed case leaves behind would wait forever, and hold this one's output open)
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf -- "$work"' EXIT
unset DEVLOOP_MAX_LANES DEVLOOP_KEEP_LANES CARGO_BUILD_JOBS
# shellcheck source=lanes.sh
source ./lanes.sh

fail() { echo "lanes self-test: $*" >&2; exit 1; }
expect() { [[ "$2" == "$3" ]] || fail "$1: expected '$2', got '$3'"; }

# --- How much fits

for it in "0 1" "1 1" "$((32 * GIB)) 1" "$((32 * GIB + 1)) 2" "$((64 * GIB)) 2" "$((64 * GIB + 1)) 4"; do
  expect "lanes in ${it% *} bytes" "${it#* }" "$(lanes_that_fit "${it% *}")"
done

limits() ( processors() { echo 64; }; set_limits "$1"; echo "$DEVLOOP_MAX_LANES $LANE_JOBS ${CARGO_BUILD_JOBS:-unset}" )
expect "limits with no budget" "1 64 unset" "$(limits 0)"
expect "limits with room" "4 16 unset" "$(limits $((500 * GIB)))"
expect "limits with CARGO_BUILD_JOBS" "4 2 8" "$(CARGO_BUILD_JOBS=8 limits $((500 * GIB)))"
expect "all processors but 4" "4 15 -4" "$(CARGO_BUILD_JOBS=-4 limits $((500 * GIB)))"
expect "all processors but too many" "1 1 -99" "$(CARGO_BUILD_JOBS=-99 limits $((500 * GIB)))"
expect "cargo's word for its default" "4 16 default" "$(CARGO_BUILD_JOBS=default limits $((500 * GIB)))"
expect "processors under OpenMP's setting" "$(processors)" "$(OMP_NUM_THREADS=1 processors)"
expect "fewer jobs than lanes" "3 1 3" "$(CARGO_BUILD_JOBS=3 limits $((500 * GIB)))"
expect "DEVLOOP_MAX_LANES wins" "2 32 unset" "$(DEVLOOP_MAX_LANES=2 limits 0)"
for it in DEVLOOP_MAX_LANES=0 CARGO_BUILD_JOBS=0 CARGO_BUILD_JOBS=many; do
  if (export "${it?}"; set_limits 0) 2>/dev/null; then fail "accepted $it"; fi
done

root="$work/cgroup"
scope="$root/user.slice/a.scope"
mkdir -p "$scope"
printf 'MemTotal: 999999999 kB\nMemAvailable: %s kB\n' $((100 * 1024 * 1024)) >"$work/meminfo"
echo "0::/user.slice/a.scope" >"$work/groups"
budget() { memory_budget "${1:-$work/groups}" "$root" "${2:-$work/meminfo}"; }

expect "no limit" $((100 * GIB)) "$(budget)"
expect "no /proc/self/cgroup" $((100 * GIB)) "$(budget "$work/missing" 2>&1)"
pages=$(($(getconf _PHYS_PAGES) * $(getconf PAGE_SIZE)))
expect "no /proc/meminfo either" "$pages" "$(budget "$work/missing" "$work/missing")"
expect "nothing to tell by" 0 "$(getconf() { return 1; }; budget "$work/missing" "$work/missing")"

echo max >"$scope/memory.high"
echo $((64 * GIB)) >"$scope/memory.max"
echo $((64 * GIB)) >"$scope/memory.current"
# (full of cached files, as after a build)
printf '%s\n' "anon $((3 * GIB))" "file $((58 * GIB))" "shmem $((2 * GIB))" "inactive_file $((50 * GIB))" \
  "active_file $((6 * GIB))" "unevictable $GIB" "slab_unreclaimable $GIB" >"$scope/memory.stat"
expect "what the kernel can't take back" $((57 * GIB)) "$(budget)"
echo $((20 * GIB)) >"$scope/memory.high"
expect "memory.high below memory.max" $((13 * GIB)) "$(budget)"
echo $((5 * GIB)) >"$scope/memory.high"
expect "past memory.high" 0 "$(budget)"
echo max >"$scope/memory.high"
echo $((10 * GIB)) >"$root/user.slice/memory.max"
echo $((4 * GIB)) >"$root/user.slice/memory.current"
expect "a group above, without memory.stat" $((6 * GIB)) "$(budget)"
rm "$root/user.slice/memory.current"
expect "a group above that doesn't say what is used" 0 "$(budget)"
rm "$root/user.slice/memory.max" "$scope"/memory.*
echo $((40 * GIB)) >"$root/memory.max"
echo $((30 * GIB)) >"$root/memory.current"
echo "0::/not/mounted/here" >"$work/groups"
printf '%s\n' "inactive_file $((20 * GIB))" "active_file $((20 * GIB))" >"$root/memory.stat"
expect "a container's mount, with more cached than used" $((40 * GIB)) "$(budget)"
rm "$root"/memory.*
mkdir -p "$root/memory/a"
echo "4:memory:/a" >"$work/groups"
echo 9223372036854771712 >"$root/memory/memory.limit_in_bytes"
echo $((16 * GIB)) >"$root/memory/a/memory.limit_in_bytes"
echo $((12 * GIB)) >"$root/memory/a/memory.usage_in_bytes"
printf '%s\n' "inactive_file 1" "active_file 1" "total_inactive_file $((7 * GIB))" \
  "total_active_file $((3 * GIB))" >"$root/memory/a/memory.stat"
expect "cgroup v1" $((14 * GIB)) "$(budget)"

# --- Where the lanes write

lanes="$work/lanes"
mkdir -p "$lanes"/run.{dead,kept,unlocked,old}
touch "$lanes"/run.{dead,kept}/.lock "$lanes/run.kept/.keep"
touch -d '2 days ago' "$lanes/run.old"
mkfifo "$work/hold"
( open_lane_run "$lanes"; echo "$DEVLOOP_LANE_ROOT" >"$work/live"; read -r _ <"$work/hold"; close_lane_run ) &
holder=$!
until [[ -s "$work/live" ]]; do kill -0 "$holder" 2>/dev/null || fail "no run was opened"; sleep 0.01; done
live=$(<"$work/live")
mkdir "$lanes/run.dead2"
touch "$lanes/run.dead2/.lock"
(
  # Each removal is watched: the lock must still be held when it happens.
  rm() {
    local it=${!#}
    if [[ -e "$it/.lock" ]] && flock --exclusive --nonblock "$it/.lock" true; then echo "$it" >>"$work/unheld"; fi
    command rm "$@"
  }
  DEVLOOP_KEEP_LANES=1
  open_lane_run "$lanes"
  [[ -e "$DEVLOOP_LANE_ROOT/.keep" ]] || fail "DEVLOOP_KEEP_LANES left no .keep"
  DEVLOOP_KEEP_LANES=""
  close_lane_run
)
[[ ! -e "$work/unheld" ]] || fail "removed without its lock: $(<"$work/unheld")"
expect "the runs that are left" "$(printf '%s\n' "$live" "$lanes"/run.{kept,unlocked} | LC_ALL=C sort)" \
  "$(printf '%s\n' "$lanes"/run.* | LC_ALL=C sort)"
echo >"$work/hold"
wait "$holder"
[[ ! -e "$live" ]] || fail "a run that ended left its directory"

# While another run opens or prunes, a new one waits, and has made nothing that could be taken for a dead run's.
exec {held}>>"$lanes/.prune.lock"
flock --exclusive "$held"
before=$(echo "$lanes"/run.*)
( exec {held}>&-; open_lane_run "$lanes"; close_lane_run ) &
waiter=$!
sleep 0.2
expect "the runs while another prunes" "$before" "$(echo "$lanes"/run.*)"
kill -0 "$waiter" 2>/dev/null || fail "a run didn't wait for the one that prunes"
exec {held}>&-
wait "$waiter"

# A run whose directory is removed before it is locked makes another.
( flock() {
    command flock "$@"
    if [[ "$1" == --shared && ! -e "$work/removed" ]]; then touch "$work/removed"; rm -rf "$DEVLOOP_LANE_ROOT"; fi
  }
  open_lane_run "$lanes"
  [[ -e "$work/removed" && -e "$DEVLOOP_LANE_ROOT/.lock" ]] || fail "kept a removed directory"
  close_lane_run )

# Many shells open, prune and close at once, and every third leaves its directory as a killed run does.
racers=()
for racer in {1..8}; do
  ( for turn in {1..10}; do
      open_lane_run "$lanes"
      for it in 1 2 3; do
        [[ -e "$DEVLOOP_LANE_ROOT/.lock" ]] || fail "a live run's directory was removed"
        sleep 0.00$((RANDOM % 9))
      done
      if (( (racer + turn) % 3 )); then close_lane_run; else exec {DEVLOOP_RUN_LOCK_FD}>&-; fi
    done ) &
  racers+=($!)
done
for it in "${racers[@]}"; do wait "$it" || fail "a racing run failed"; done
( open_lane_run "$lanes"; close_lane_run )
expect "the runs that the race left" "$lanes/run.kept $lanes/run.unlocked" "$(echo "$lanes"/run.*)"

# --- The lanes

# try NAME SCRIPT: runs SCRIPT in a shell of its own with lanes, as devloop.sh does, and keeps its log and status.
try() {
  local status=0
  timeout 60 bash -c 'set -euo pipefail; source ./lanes.sh; work=$1; open_lane_run "$work/lanes"
    trap "end_lanes; close_lane_run" EXIT
    until_there() { until [[ -e "$1" ]]; do sleep 0.01; done; }
    '"$2" try "$work" >"$work/log" 2>&1 || status=$?
  echo "$1: status $status"
  cat "$work/log"
}
# A slow lane is started first, and only the fourth step, which needs a free slot, lets it end.
expect "a lane that ends first frees its slot" "order: status 0
slow jobs=3
quick jobs=3
third jobs=3" "$(try order '
  DEVLOOP_MAX_LANES=2 LANE_JOBS=3
  slow() { echo "slow jobs=$CARGO_BUILD_JOBS"; until_there "$work/third-ran"; }
  quick() { echo "quick jobs=$CARGO_BUILD_JOBS"; }
  third() { echo "third jobs=$CARGO_BUILD_JOBS"; touch "$work/third-ran"; }
  lane slow slow; lane quick quick; lane third third
  join slow; join quick; join third')"
expect "one lane at a time, and the foreground is one" "alone: status 0
first-ended jobs=unset
first" "$(try alone '
  DEVLOOP_MAX_LANES=1 LANE_JOBS=3
  first() { echo first; sleep 0.1; touch "$work/first-ended"; }
  foreground() { [[ ! -e "$work/first-ended" ]] || echo "first-ended jobs=${CARGO_BUILD_JOBS:-unset}"; }
  lane first first; beside_lanes foreground; join first')"
expect "the foreground shares while a lane runs, and not after" "share: status 0
jobs=3
first
jobs=12" "$(try share '
  DEVLOOP_MAX_LANES=2 LANE_JOBS=3 CARGO_BUILD_JOBS=12
  first() { echo first; until_there "$work/foreground-ran"; }
  foreground() { echo "jobs=$CARGO_BUILD_JOBS"; touch "$work/foreground-ran"; }
  lane first first; beside_lanes foreground; join first; beside_lanes foreground')"
expect "a lane that fails ends the run, with the lanes that still run" "failure: status 7
bad
devloop.sh: the step above failed (lane bad, status 7)" "$(try failure '
  DEVLOOP_MAX_LANES=2 LANE_JOBS=1
  endless() { sleep 1000; }
  bad() { echo bad; exit 7; }
  lane endless endless; lane bad bad; lane never never; echo "went on"' | grep -v Terminated)"
expect "the runs that the lanes left" "$lanes/run.kept $lanes/run.unlocked" "$(echo "$lanes"/run.*)"

echo "   ok — lanes self-test"
