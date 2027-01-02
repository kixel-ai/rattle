#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Keeps `main` close to `proved`, the branch that nightly.yml moves to each commit whose proofs passed. Once the
# landing base is more than 20 commits or 4 hours ahead of it, a batch may have only what helps it catch up: commits
# titled `fix` or `revert`, and those that change only Markdown.
#
# A proof run takes up to 80 minutes, and a commit may first wait for the one before, so 4 hours means a failure.
set -euo pipefail
max_commits=20 max_seconds=$((4 * 60 * 60))

cd "$(git rev-parse --show-toplevel)"
base=$(git merge-base "${QUEST_LAND_BASE:-origin/main}" HEAD)
if [[ -n "${PROVED:-}" ]]; then
  proved=$PROVED
else
  # An unreachable remote fails here, and only a missing branch gives no line.
  remote=${PROVED_REMOTE:-origin}
  proved=$(git ls-remote "$remote" refs/heads/proved | cut -f1)
  if [[ -z "$proved" ]]; then
    echo "There is no \`proved\` branch yet, so nothing to compare."
    exit 0
  fi
  git cat-file -e "$proved^{commit}" 2>/dev/null || git fetch -q "$remote" "$proved"
fi
if ! git merge-base --is-ancestor "$proved" "$base"; then
  # A run may finish while a batch is tested, and then `proved` is past this base.
  git merge-base --is-ancestor "$base" "$proved" && exit 0
  echo "error: \`proved\` ($proved) isn't on main" >&2
  exit 1
fi

mapfile -t times < <(git log --reverse --format=%ct "$proved..$base")
commits=${#times[@]}
age=$(( commits == 0 ? 0 : $(date +%s) - times[0] ))
echo "main is $commits commits ahead of \`proved\`, and the first landed $((age / 60)) minutes ago."
(( commits > max_commits || age > max_seconds )) || exit 0

status=0
while read -r commit subject; do
  [[ "$subject" =~ ^([Ff]ix|[Rr]evert)([^[:alnum:]]|$) ]] && continue
  git diff --quiet "$commit^" "$commit" -- . ':!*.md' && continue
  echo "error: this has to wait: $subject" >&2
  status=1
done < <(git log --no-merges --format='%H %s' "$base..HEAD")
if (( status )); then
  echo "Until \`proved\` catches up, only fixes, reverts and documentation land. The issue \"main is not proved\" has the failing run." >&2
fi
exit "$status"
