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
  uuid() {
    dwarfdump --uuid "$1" | awk '/^UUID: / { gsub("-", "", $2); print tolower($2) }'
  }
  exe=$(uuid "$work/program")
  [[ ${#exe} == 32 ]]
  grep -Eq "^Build src-[^.]+\.bid-$exe$" "$work/output"

  # Keep the executable fixed and change just the loaded facade. Both UUIDs
  # must appear in the stamp, in order, and the old cache must be unusable.
  dylib="$work/libantt_facade.dylib"
  for variant in 1 2; do
    echo "int variant(void) { return $variant; }" > "$work/variant.c"
    ${CC:-cc} -dynamiclib "$work/variant.c" -Wl,-force_load,"$work/libantt.a" \
      "${link_flags[@]}" -o "$dylib"
    if [[ $variant == 1 ]]; then
      ${CC:-cc} image/static/fixture/main.c "$dylib" -o "$work/dynamic"
      host=$(uuid "$work/dynamic")
      [[ ${#host} == 32 ]]
    fi
    facade=$(uuid "$dylib")
    [[ ${#facade} == 32 && $facade != "${previous:-}" ]]
    previous=$facade
    "$work/dynamic" "$cache" > "$work/dynamic-output"
    grep -Eq "^Build src-[^.]+\.bid-$host$facade$" "$work/dynamic-output"
    # Verify that checking the same source actually wrote an artifact under
    # the new identity, even though the executable has not changed.
    find "$cache" -name '*.oantt' -exec grep -alF ".bid-$host$facade" {} + > "$work/matching"
    test -s "$work/matching"
  done
  # Restore the static fixture's artifact before checking reuse below.
  "$work/program" "$cache" >/dev/null
fi
stamp=$(sed -n 's/^Build //p' "$work/output")
find "$cache" -type f -name '*.oantt' -exec grep -alF "$stamp" {} + > "$work/matching"
artifact=$(head -1 "$work/matching")
[ -n "$artifact" ] || { echo "the fixture did not write an .oantt cache artifact" >&2; exit 1; }
# A cache hit must leave the artifact alone, even within one clock tick.
touch -t 200001010000 "$artifact" "$work/unchanged"
"$work/program" "$cache" >/dev/null
[[ -f "$artifact" && ! "$artifact" -nt "$work/unchanged" ]]
echo "The static library links and runs."
