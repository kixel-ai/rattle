#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Tests check-proved-lag.sh on small repositories.
set -euo pipefail
script=$(realpath "$(dirname "$0")/check-proved-lag.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
unset QUEST_LAND_BASE PROVED PROVED_REMOTE GIT_DIR GIT_WORK_TREE

# commit AGE SUBJECT FILE: a commit that landed AGE minutes ago.
commit() {
  echo "$RANDOM $2" >> "$3"
  git add . && GIT_COMMITTER_DATE="@$(( $(date +%s) - $1 * 60 )) +0000" git commit -qm "$2"
}
# expect STATUS NAME: runs the script with main as the base.
expect() {
  local status=0
  QUEST_LAND_BASE=main PROVED_REMOTE=. "$script" > "$work/out" 2>&1 || status=$?
  [[ "$status" == "$1" ]] || { echo "$2: exited with $status, not $1" >&2; cat "$work/out" >&2; exit 1; }
}
# start AGE COUNT: `proved`, then COUNT commits on main, the first of which landed AGE minutes ago.
start() {
  rm -rf "$work/repo" && git init -q -b main "$work/repo" && cd "$work/repo"
  commit 9999 "Start" code && git branch proved
  for ((i = 0; i < $2; i++)); do commit "$(( i == 0 ? $1 : 1 ))" "Add $i" code; done
  git checkout -qb batch
}

start 30 20; commit 0 "Add a feature" code; expect 0 "a feature while main is close"
start 30 21; commit 0 "Add a feature" code; expect 1 "a feature 21 commits ahead"
start 300 1; commit 0 "Add a feature" code; expect 1 "a feature 5 hours ahead"
start 300 1; commit 0 "fix(core): mend it" code; commit 0 "Revert \"Add 0\"" code; commit 0 "Plan it" notes.md; expect 0 "fixes, reverts and documents"
start 300 1; commit 0 "fixture: add one" code; expect 1 "a title that only starts like a fix"
start 300 1; commit 0 "docs: with code" code; expect 1 "code titled as documentation"
start 300 1; commit 0 "Add a feature" code; git branch -qf proved main; expect 0 "a proved base"
start 300 1; commit 0 "Add a feature" code; git branch -qf proved HEAD; expect 0 "a run that finished meanwhile"
start 300 1; commit 0 "Add a feature" code; git branch -qD proved; expect 0 "no branch yet"
start 300 1; git checkout -q --orphan elsewhere; commit 0 "Other" code; git branch -qf proved; git checkout -q batch; expect 1 "proved off main"
start 300 1; commit 0 "Add a feature" code; status=0
QUEST_LAND_BASE=main PROVED_REMOTE=$work/none "$script" > /dev/null 2>&1 || status=$?
(( status )) || { echo "an unreachable remote passed" >&2; exit 1; }
echo "check-proved-lag.sh: 11 cases pass"
