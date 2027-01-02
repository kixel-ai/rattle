#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Print this Linux host's RAM and the tightest cgroup v2 limit on this process, in MiB. A 0 means unknown or none.
set -euo pipefail

host_mb=0 cgroup_mb=0
if [[ -r /proc/meminfo ]]; then
  host_mb=$(awk '/^MemTotal:/ { print int($2 / 1024); exit }' /proc/meminfo)
fi
if [[ -r /proc/self/cgroup ]]; then
  dir="/sys/fs/cgroup$(awk -F: '$1 == "0" { print $3; exit }' /proc/self/cgroup)"
  while true; do
    for file in memory.max memory.high; do
      limit=$(cat "$dir/$file" 2>/dev/null || true)
      if [[ "$limit" =~ ^[0-9]+$ && "$limit" -gt 0 ]]; then
        mb=$(( limit / 1048576 ))
        if (( cgroup_mb == 0 || mb < cgroup_mb )); then cgroup_mb=$mb; fi
      fi
    done
    [[ "$dir" == /sys/fs/cgroup || "$dir" == / ]] && break
    dir=$(dirname "$dir")
  done
fi
echo "$host_mb $cgroup_mb"
