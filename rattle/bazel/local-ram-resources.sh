#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Print the local Bazel RAM budget in megabytes. The JVM and Bazel's own bookkeeping keep 4 GiB
# outside action reservations. The remaining budget is limited to 80% so the proof actions' memory
# reservations continue to describe their measured working sets rather than their peak RSS.

set -euo pipefail

host_kib=$(awk '/^MemTotal:/ { print $2; exit }' /proc/meminfo)
limit_kib=$host_kib
cgroup=$(awk -F: '$1 == 0 { print $3; exit }' /proc/self/cgroup 2>/dev/null || true)
directory=/sys/fs/cgroup$cgroup

# Check this cgroup and each ancestor. memory.high is a useful bound for a throttled scope even
# when memory.max is unlimited. A host without cgroup v2 simply uses MemTotal.
while [ -d "$directory" ]; do
  for name in memory.max memory.high; do
    file=$directory/$name
    [ -r "$file" ] || continue
    cap=$(cat "$file")
    if [[ $cap =~ ^[0-9]+$ ]]; then
      cap_kib=$((cap / 1024))
      (( cap_kib < limit_kib )) && limit_kib=$cap_kib
    fi
  done
  [ "$directory" = /sys/fs/cgroup ] && break
  directory=${directory%/*}
done

headroom_kib=$((limit_kib - 4096 * 1024))
(( headroom_kib < 1024 )) && headroom_kib=1024
budget_mb=$((headroom_kib * 80 / 100 / 1024))
host_budget_mb=$((host_kib * 35 / 100 / 1024))
(( budget_mb > host_budget_mb )) && budget_mb=$host_budget_mb
(( budget_mb < 1 )) && budget_mb=1
printf '%s\n' "$budget_mb"
