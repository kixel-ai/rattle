#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# in-turn-if-tight.sh COMMAND...: runs one such command at a time in this checkout if memory is short.
#
# rattle-proofs.sh gives Bazel 80% of what a cgroup has beyond 4 GiB, and the fat LTO of check-static.sh takes up to
# 8 GiB beside it. Below 48 GiB, where those sum to 43, the two would leave too little for the rest.
set -euo pipefail

# Only Linux runs both.
[[ "$(uname)" == Linux ]] || exec "$@"

root=$(git rev-parse --show-toplevel)
read -r host_mb cgroup_mb < <("$root/scripts/memory-limit.sh")
limit_mb=$host_mb
if (( cgroup_mb > 0 && (limit_mb == 0 || cgroup_mb < limit_mb) )); then limit_mb=$cgroup_mb; fi
(( limit_mb < ${RATTLE_TIGHT_MEMORY_MB:-49152} )) || exec "$@"

mkdir -p "$root/rattle/build"
echo "in-turn-if-tight: ${limit_mb} MiB, so this takes turns: $*" >&2
# --close keeps the lock from a Bazel server that outlives the command.
exec flock --close "$root/rattle/build/heavy-task.lock" "$@"
