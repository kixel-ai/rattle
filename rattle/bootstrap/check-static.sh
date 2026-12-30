#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Fails unless a C program can link what build-static.sh makes of a few shims, and call antt through them.
# CC is a C compiler for TARGET, whose programs this machine can run.

set -euo pipefail
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

./build-static.sh image/static/fixture/antt.shims "$work/libantt.a"
target=${TARGET:-$(rustc --print host-tuple)}
case "$target" in
  *-apple-darwin)
    # Apple ld creates LC_UUID itself. -ldl and GNU's --build-id are Linux-only.
    link_flags=(-lpthread -lm)
    ;;
  *)
    link_flags=(-Wl,--build-id=sha1 -lpthread -lm -ldl)
    ;;
esac
# A linker using --as-needed must see the archive's references before its libraries.
${CC:-cc} image/static/fixture/main.c "$work/libantt.a" "${link_flags[@]}" -o "$work/program"
cache="$work/cache"
mkdir -p "$cache"
"$work/program" "$cache" | tee "$work/output"
grep -Eq '^Build src-[^.]+\.bid-[0-9a-f]+$' "$work/output"
tail -n2 "$work/output" > "$work/names"
diff - "$work/names" <<'EOF'
Host.Numbers
Host.Types.T
EOF
if [[ "$target" == *-apple-darwin ]]; then
  otool -l "$work/program" | grep -q 'LC_UUID'
  dwarfdump --uuid "$work/program" | grep -Eq 'UUID: [0-9A-Fa-f-]+ '
fi
artifact=$(find "$cache" -type f -name '*.oantt' -print | head -1)
[ -n "$artifact" ] || { echo "the fixture did not write an .oantt cache artifact" >&2; exit 1; }
if [[ "$target" == *-apple-darwin ]]; then
  stamp=$(stat -f '%m' "$artifact")
else
  stamp=$(stat -c '%Y' "$artifact")
fi
sleep 1
"$work/program" "$cache" >/dev/null
if [[ "$target" == *-apple-darwin ]]; then
  test "$(stat -f '%m' "$artifact")" = "$stamp"
else
  test "$(stat -c '%Y' "$artifact")" = "$stamp"
fi
echo "The static library links and runs."
