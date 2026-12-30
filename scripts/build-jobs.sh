#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Print a memory-bounded Cargo job count, honoring an explicit CARGO_BUILD_JOBS.
# Usage: scripts/build-jobs.sh [GIB_PER_JOB] [MAX_JOBS]
set -euo pipefail

if [[ -n "${CARGO_BUILD_JOBS:-}" ]]; then
  printf '%s\n' "$CARGO_BUILD_JOBS"
  exit 0
fi

gib_per_job=${1:-6}
max_jobs=${2:-8}

avail_mb() {
  local mem_mb=""
  if [[ -r /proc/meminfo ]]; then
    mem_mb=$(awk '/^MemAvailable:/ { print int($2 / 1024); exit }' /proc/meminfo)
  elif command -v sysctl >/dev/null 2>&1; then
    local bytes
    bytes=$(sysctl -n hw.memsize 2>/dev/null || echo 0)
    mem_mb=$(( bytes / 1048576 ))
  fi

  # Walk the active cgroup v2 hierarchy so container / systemd scope limits win.
  if [[ -r /proc/self/cgroup ]]; then
    local rel dir limit current free_mb
    rel=$(awk -F: '$1 == "0" { print $3; exit }' /proc/self/cgroup)
    dir="/sys/fs/cgroup${rel}"
    while true; do
      for file in memory.max memory.high; do
        if [[ -r "$dir/$file" ]]; then
          limit=$(cat "$dir/$file" 2>/dev/null || true)
          if [[ "$limit" =~ ^[0-9]+$ && "$limit" -gt 0 ]]; then
            current=0
            if [[ -r "$dir/memory.current" ]]; then
              current=$(cat "$dir/memory.current" 2>/dev/null || echo 0)
            fi
            # Exclude reclaimable inactive_file page cache so warm build caches do not pin jobs to 1.
            if [[ -r "$dir/memory.stat" ]]; then
              local inactive_file
              inactive_file=$(awk '$1 == "inactive_file" { print $2; exit }' "$dir/memory.stat" 2>/dev/null || echo 0)
              if [[ "$inactive_file" =~ ^[0-9]+$ && "$inactive_file" -le "$current" ]]; then
                current=$(( current - inactive_file ))
              fi
            fi
            # Use total limit minus 2 GiB headroom (or remaining headroom if larger).
            free_mb=$(( (limit - current) / 1048576 ))
            local cap_mb=$(( limit / 1048576 ))
            if (( cap_mb > 2048 )); then
              cap_mb=$(( cap_mb - 2048 ))
            fi
            if (( free_mb < cap_mb )); then
              cap_mb=$free_mb
            fi
            if [[ -z "$mem_mb" || "$cap_mb" -lt "$mem_mb" ]]; then
              mem_mb=$cap_mb
            fi
          fi
        fi
      done
      [[ "$dir" == "/sys/fs/cgroup" || "$dir" == "/" ]] && break
      dir=$(dirname "$dir")
    done
  fi

  if [[ -z "$mem_mb" || "$mem_mb" -lt 1024 ]]; then
    echo 1024
  else
    echo "$mem_mb"
  fi
}

ncpu=1
if command -v nproc >/dev/null 2>&1; then
  ncpu=$(nproc)
elif command -v sysctl >/dev/null 2>&1; then
  ncpu=$(sysctl -n hw.ncpu 2>/dev/null || echo 1)
fi

mb=$(avail_mb)
jobs=$(( mb / (gib_per_job * 1024) ))
if (( jobs < 1 )); then jobs=1; fi
if (( jobs > ncpu )); then jobs=$ncpu; fi
if (( jobs > max_jobs )); then jobs=$max_jobs; fi
printf '%s\n' "$jobs"
