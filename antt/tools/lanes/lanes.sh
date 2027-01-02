# SPDX-License-Identifier: Apache-2.0

# shellcheck shell=bash
# What devloop.sh runs its long steps with: how many fit this machine, where they write, and how they are waited for.
# It is sourced, under set -euo pipefail, and does nothing by itself. self-test.sh, beside it, tests it.

GIB=$((1024 * 1024 * 1024))

# --- How much fits -----------------------------------------------------------------------------------------------

# memory_in_use DIR: the bytes in the cgroup DIR that the kernel cannot take back. Cached files are not counted: a
# build fills its cgroup with them up to the limit, and the kernel drops them when a program needs the room.
memory_in_use() {
  local file total="" used=""
  for file in "$1/memory.current" "$1/memory.usage_in_bytes"; do
    if [[ -r "$file" ]]; then
      total=$(<"$file")
      break
    fi
  done
  if [[ -r "$1/memory.stat" ]]; then
    # (cgroup v1 has no "anon", and its lines "total_..." count the groups below too, as the limit does)
    used=$(awk -v total="$total" '
      { of[$1] = $2 }
      END {
        if ("anon" in of) {
          printf "%.0f", of["anon"] + of["shmem"] + of["unevictable"] + of["slab_unreclaimable"]
        } else if (total != "" && "total_inactive_file" in of) {
          used = total - of["total_inactive_file"] - of["total_active_file"]
          printf "%.0f", (used > 0 ? used : 0)
        } else if (total != "" && "inactive_file" in of) {
          used = total - of["inactive_file"] - of["active_file"]
          printf "%.0f", (used > 0 ? used : 0)
        }
      }' "$1/memory.stat") || used=""
  fi
  printf '%s\n' "${used:-$total}"
}

# memory_budget [CGROUP_FILE [CGROUP_ROOT [MEMINFO]]]: prints the bytes that this process may still fill: the least
# of what the machine has available and what each cgroup above the process leaves. 0 if nothing is left, and also if
# nothing can be told. (The arguments are for the self-test.)
memory_budget() {
  local groups=${1:-/proc/self/cgroup} root=${2:-/sys/fs/cgroup} meminfo=${3:-/proc/meminfo}
  local budget="" pages page_size path dir file limit used left
  if [[ -r "$meminfo" ]]; then
    budget=$(awk '/^MemAvailable:/ { printf "%.0f", $2 * 1024; exit }' "$meminfo")
  fi
  if [[ ! "$budget" =~ ^[0-9]+$ ]]; then
    pages=$(getconf _PHYS_PAGES 2>/dev/null) || pages=0
    page_size=$(getconf PAGE_SIZE 2>/dev/null) || page_size=0
    [[ "$pages" =~ ^[0-9]+$ && "$page_size" =~ ^[0-9]+$ ]] && budget=$((pages * page_size)) || budget=0
  fi
  if [[ -r "$groups" ]]; then
    # A process can run in a scope far below the cgroup mount, and any group on the way up may hold the limit. In a
    # container the path may name groups that are not mounted, and the mount itself holds it.
    while IFS=: read -r _ _ path; do
      [[ "$path" == /* ]] || continue
      for dir in "$root${path%/}" "$root/memory${path%/}"; do
        while true; do
          for file in memory.max memory.high memory.limit_in_bytes; do
            [[ -r "$dir/$file" ]] || continue
            limit=$(<"$dir/$file")
            # ("max", and the huge number that v1 writes for it, are no limit)
            [[ "$limit" =~ ^[0-9]+$ && "$limit" -lt $((1 << 60)) ]] || continue
            used=$(memory_in_use "$dir")
            # (a limit with no word of what is used leaves nothing that can be counted on)
            [[ "$used" =~ ^[0-9]+$ ]] || used=$limit
            left=$((limit > used ? limit - used : 0))
            (( left < budget )) && budget=$left
          done
          [[ "$dir" == "$root" || "$dir" == "$root/memory" ]] && break
          dir=${dir%/*}
        done
      done
    done <"$groups"
  fi
  printf '%s\n' "$budget"
}

# lanes_that_fit BYTES: how many long steps may run at a time. A whole run with every lane peaked at 38 GB.
lanes_that_fit() {
  if (( $1 <= 32 * GIB )); then
    echo 1
  elif (( $1 <= 64 * GIB )); then
    echo 2
  else
    echo 4
  fi
}

# (nproc alone would take OMP_NUM_THREADS for an answer)
processors() {
  env -u OMP_NUM_THREADS -u OMP_THREAD_LIMIT nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1
}

# cargo_jobs: how many jobs one cargo would run, by its own reading of CARGO_BUILD_JOBS: below zero, it counts down
# from the processors.
cargo_jobs() {
  local jobs=${CARGO_BUILD_JOBS:-default}
  if [[ "$jobs" == default ]]; then
    processors
  elif [[ "$jobs" =~ ^[1-9][0-9]*$ ]]; then
    echo "$jobs"
  elif [[ "$jobs" =~ ^-[1-9][0-9]*$ ]]; then
    jobs=$(($(processors) + jobs))
    echo $((jobs > 1 ? jobs : 1))
  else
    echo "devloop.sh: CARGO_BUILD_JOBS is no number of jobs: $jobs" >&2
    return 2
  fi
}

# set_limits BYTES: sets DEVLOOP_MAX_LANES, unless it is set, and LANE_JOBS, the cargo jobs of one lane. The lanes
# share what one cargo would use. CARGO_BUILD_JOBS itself stays, for the steps that run alone.
set_limits() {
  local jobs
  if [[ -n "${DEVLOOP_MAX_LANES:-}" && ! "$DEVLOOP_MAX_LANES" =~ ^[1-9][0-9]*$ ]]; then
    echo "devloop.sh: DEVLOOP_MAX_LANES must be a positive integer" >&2
    return 2
  fi
  jobs=$(cargo_jobs) || return
  : "${DEVLOOP_MAX_LANES:=$(lanes_that_fit "$1")}"
  (( DEVLOOP_MAX_LANES <= jobs )) || DEVLOOP_MAX_LANES=$jobs
  LANE_JOBS=$((jobs / DEVLOOP_MAX_LANES))
}

# --- Where a run's lanes write -----------------------------------------------------------------------------------

# lock_is_deleted FD: whether the file behind FD has been removed, so that a lock on it holds nobody off.
lock_is_deleted() {
  [[ "$(readlink "/proc/$BASHPID/fd/$1" 2>/dev/null)" == *" (deleted)" ]]
}

# open_lane_run LANES: makes this run's directory in LANES and removes those that dead runs left there. Sets
# DEVLOOP_LANE_ROOT to it and DEVLOOP_RUN_LOCK_FD to a shared lock in it, which is what says that the run lives.
# LANES/.prune.lock is held throughout, so no other run sees the directory before it is locked.
open_lane_run() {
  local lanes=$1 prune_lock_fd attempt
  DEVLOOP_LANE_ROOT=""
  mkdir -p "$lanes"
  exec {prune_lock_fd}>>"$lanes/.prune.lock"
  flock --exclusive "$prune_lock_fd"
  # (a devloop.sh of before this lock may still remove the directory until it is locked: then another is made)
  for attempt in 1 2 3; do
    DEVLOOP_LANE_ROOT=$(mktemp -d "$lanes/run.XXXXXXXX")
    if exec {DEVLOOP_RUN_LOCK_FD}>>"$DEVLOOP_LANE_ROOT/.lock"; then
      flock --shared "$DEVLOOP_RUN_LOCK_FD"
      if { [[ "${DEVLOOP_KEEP_LANES:-}" != 1 ]] || : >"$DEVLOOP_LANE_ROOT/.keep"; } \
        && ! lock_is_deleted "$DEVLOOP_RUN_LOCK_FD"; then
        break
      fi
      exec {DEVLOOP_RUN_LOCK_FD}>&-
    fi
    DEVLOOP_LANE_ROOT=""
  done
  if [[ -z "$DEVLOOP_LANE_ROOT" ]]; then
    echo "devloop.sh: the run's directory in $lanes was removed $attempt times while it was being made" >&2
    return 1
  fi
  prune_stale_lane_runs "$lanes"
  exec {prune_lock_fd}>&-
}

# prune_stale_lane_runs LANES: for open_lane_run, which holds LANES/.prune.lock.
prune_stale_lane_runs() {
  local run run_lock_fd
  for run in "$1"/run.*; do
    [[ -d "$run" && "$run" != "$DEVLOOP_LANE_ROOT" && ! -e "$run/.keep" ]] || continue
    if [[ -e "$run/.lock" ]]; then
      # (its run may end and remove it at any point here)
      { exec {run_lock_fd}<"$run/.lock"; } 2>/dev/null || continue
      if flock --exclusive --nonblock "$run_lock_fd"; then
        rm -rf -- "$run" || echo "devloop.sh: could not prune stale lane root $run" >&2
      fi
      exec {run_lock_fd}>&-
    # Without a lock nothing says whether it lives: it was killed while it was being made, or is just being removed.
    # No run lasts a day.
    elif [[ -n "$(find "$run" -maxdepth 0 -mmin +1440 2>/dev/null)" ]]; then
      rm -rf -- "$run" || echo "devloop.sh: could not prune stale lane root $run" >&2
    fi
  done
}

# (the directory goes first, while the lock still holds other runs off it)
close_lane_run() {
  if [[ "${DEVLOOP_KEEP_LANES:-}" != 1 ]]; then
    rm -rf -- "$DEVLOOP_LANE_ROOT" || echo "devloop.sh: could not remove lane root $DEVLOOP_LANE_ROOT" >&2
  fi
  exec {DEVLOOP_RUN_LOCK_FD}>&-
}

# --- The lanes ---------------------------------------------------------------------------------------------------

#   lane NAME FUNCTION       starts FUNCTION in a shell of its own and keeps what it prints. With DEVLOOP_MAX_LANES
#                            running, it first waits for whichever ends first
#   join NAME                waits for it, prints that where the step always stood in this log, and fails if it failed
#   beside_lanes COMMAND...  runs COMMAND in the foreground as if it were a lane: one of the DEVLOOP_MAX_LANES, and
#                            with a lane's share of cargo's jobs while another runs
# A lane that fails while another waits for its place is printed there and then, and the run ends.
LANE_ORDER=()
declare -A LANE_PID=()
declare -A LANE_STATUS=()

lane() {
  leave_lanes $((DEVLOOP_MAX_LANES - 1))
  # shellcheck disable=SC2030 # both are meant for the lane's shell alone
  ( set -euo pipefail
    LANE=$1
    export CARGO_BUILD_JOBS=$LANE_JOBS
    "$2"
  ) >"$DEVLOOP_LANE_ROOT/$1.out" 2>&1 </dev/null &
  LANE_PID[$1]=$!
  LANE_ORDER+=("$1")
}

join() {
  if [[ -z "${LANE_STATUS[$1]+set}" ]]; then
    [[ -n "${LANE_PID[$1]+set}" ]] || {
      echo "devloop.sh: unknown lane $1" >&2
      return 2
    }
    end_of_lane "$1"
  fi
  cat "$DEVLOOP_LANE_ROOT/$1.out"
  [[ "${LANE_STATUS[$1]}" == 0 ]] || echo "devloop.sh: the step above failed (lane $1, status ${LANE_STATUS[$1]})"
  return "${LANE_STATUS[$1]}"
}

beside_lanes() {
  leave_lanes $((DEVLOOP_MAX_LANES - 1))
  if [[ -n "$(jobs -rp)" ]]; then
    # shellcheck disable=SC2031 # the lanes' own setting is not meant here
    CARGO_BUILD_JOBS=$LANE_JOBS "$@"
  else
    "$@"
  fi
}

# leave_lanes N: waits until at most N lanes are left. Of those that have ended, the one started first is taken first.
leave_lanes() {
  local name running
  while (( ${#LANE_PID[@]} > $1 )); do
    running=$'\n'$(jobs -rp)$'\n'
    for name in "${LANE_ORDER[@]}"; do
      [[ -n "${LANE_PID[$name]+set}" && "$running" != *$'\n'"${LANE_PID[$name]}"$'\n'* ]] || continue
      end_of_lane "$name"
      [[ "${LANE_STATUS[$name]}" == 0 ]] || join "$name"
      continue 2
    done
    # (it says which has ended by its status alone, so the next turn looks)
    wait -n || true
  done
}

# end_of_lane NAME: waits for it, keeps its status in LANE_STATUS and removes what it built.
end_of_lane() {
  local status=0
  wait "${LANE_PID[$1]}" || status=$?
  unset "LANE_PID[$1]"
  LANE_STATUS[$1]=$status
  [[ "$status" != 0 ]] || remove_lane_builds "$1"
}

remove_lane_builds() {
  [[ "${DEVLOOP_KEEP_LANES:-}" != 1 ]] || return 0
  rm -rf -- "${DEVLOOP_LANE_ROOT:?}/$1" || echo "devloop.sh: could not remove lane $1" >&2
}

# Ends the lanes that still run, each with all that it started.
end_lanes() {
  local name
  for name in "${!LANE_PID[@]}"; do
    end_with_children "${LANE_PID[$name]}"
    wait "${LANE_PID[$name]}" || true
    remove_lane_builds "$name"
  done
}

# (the parent first, so that it starts nothing new while its children are being ended)
end_with_children() {
  local child children
  children=$(pgrep -P "$1" || true)
  kill -TERM "$1" 2>/dev/null || true
  for child in $children; do end_with_children "$child"; done
}

# Called first in a lane: gives its cargo directories of its own, so that it waits for no other's lock.
apart() {
  # shellcheck disable=SC2031 # this runs in the lane's shell, where LANE is set
  export CARGO_TARGET_DIR="$DEVLOOP_LANE_ROOT/$LANE/target" CARGO_BUILD_BUILD_DIR="$DEVLOOP_LANE_ROOT/$LANE/build"
}
# The same with no incremental cache, which would take gigabytes of disk.
apart_and_small() {
  apart
  export CARGO_INCREMENTAL=0
}
