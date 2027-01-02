#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

# Tests that only --reuse-image-cache reads RATTLE_COMPILER_CACHE/image, and that it takes only an intact image made
# of the same sources. Cargo is replaced, so this builds nothing.

set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")/.."
source bootstrap/steps.sh
here=$PWD

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "check-image-cache: $*" >&2; exit 1; }

# Options are checked before anything is built.
refuse() { local status=0; "${@:2}" > "$work/log" 2>&1 || status=$?; [ $status = 2 ] || { cat "$work/log" >&2; fail "$1"; }; }
export RATTLE_COMPILER_CACHE=$work/cache
refuse "a bootstrap without a seed reuses an image" ./bootstrap.sh --reuse-image-cache
refuse "an unknown option passes for a seed" ./bootstrap.sh --reuse-image
refuse "a baseline build reuses an image" ./bootstrap-dev.sh --reuse-image-cache /bin/true
refuse "it needs no cache" env -u RATTLE_COMPILER_CACHE ./bootstrap.sh --reuse-image-cache /bin/true
refuse "it needs no cache" env -u RATTLE_COMPILER_CACHE ./bootstrap-dev.sh --optimize --reuse-image-cache /bin/true

grep -q 'bootstrap/image' <<< "$(declare -f hash_image)" && [ -f bootstrap/image/antt.profdata.gz ] ||
  fail "the key leaves out AnTT's profile"

stamp=$(printf '%064d' 7) other_stamp=$(printf '%064d' 8)
echo shims > "$work/shims"; echo imports > "$work/imports"; echo changed > "$work/changed"
key=$(hash_pgo_image_inputs "$work/shims" "$work/imports" "$stamp")
[ "$key" = "$(hash_pgo_image_inputs "$work/shims" "$work/imports" "$stamp")" ] || fail "the key isn't stable"
[ "$key" != "$(hash_pgo_image_inputs "$work/changed" "$work/imports" "$stamp")" ] || fail "the key leaves out the shims"
[ "$key" != "$(hash_pgo_image_inputs "$work/shims" "$work/changed" "$stamp")" ] || fail "the key leaves out the imports"
[ "$key" != "$(hash_pgo_image_inputs "$work/shims" "$work/imports" "$other_stamp")" ] || fail "the key leaves out AnTT's stamp"
[ "$key" != "$(RUSTFLAGS=-Cx hash_pgo_image_inputs "$work/shims" "$work/imports" "$stamp")" ] || fail "the key leaves out RUSTFLAGS"
# PINNED is the compiler that antt's rust-toolchain.toml chooses, and DEFAULT any other folder's.
key_with() { (rustc() { if [ "${PWD##*/}" = antt ]; then echo "$pinned"; else echo "$default"; fi; }
  pinned=$1 default=$2; hash_pgo_image_inputs "$work/shims" "$work/imports" "$stamp"); }
[ "$(key_with 1 1)" = "$(key_with 1 2)" ] || fail "the key has a compiler that doesn't build the image"
[ "$(key_with 1 1)" != "$(key_with 2 1)" ] || fail "the key leaves out the compiler that builds the image"
[ "$(hash_dev_image baseline)" != "$(hash_dev_image optimize)" ] || fail "an O3 compiler passes for a baseline one"

# What build_image does in an empty folder, with these three replaced.
mkdir -p "$work/antt" "$work/tree/build/stage2" "$work/tree/bootstrap/image"
cp "$work/shims" "$work/tree/build/stage2/antt.shims"
cp "$work/imports" "$work/tree/build/stage2/rattle.imports"
gzip < /dev/null > "$work/tree/bootstrap/image/antt.profdata.gz"
hash_image() { echo sources; }
lay_out_image() { mkdir -p "$workspace"; }
cargo_in_workspace() { mkdir -p "$(dirname "$image")"; echo "built $stamp" > "$image"; }
cd "$work/tree"
key=$(hash_pgo_image_inputs build/stage2/{antt.shims,rattle.imports} "$stamp")
entry=$RATTLE_COMPILER_CACHE/image/$key
fill() { rm -rf "$RATTLE_COMPILER_CACHE/image"; echo "cached $1" > "$work/image"; store_cached_file "$RATTLE_COMPILER_CACHE/image" "$key" "$work/image" image 755; }
# expect cached|built REUSE WHY
expect() {
  (REUSE_IMAGE_CACHE=$2; build_image > /dev/null; [ "$(cut -d ' ' -f 1 "$image")" = "$1" ]) || fail "$3"
}

fill "$stamp"
expect cached 1 "it doesn't reuse a good image"
expect built 0 "it reads the cache without the option"
echo x >> "$entry/image"; expect built 1 "it takes a corrupt image"
fill "$stamp"; printf '%064d\n' 0 > "$entry/image.sha256"; expect built 1 "it takes an image with another hash"
fill "$stamp"; rm "$entry/image.sha256"; expect built 1 "it takes an image without a hash"
fill "$stamp"; mv "$entry/image" "$work/elsewhere"; ln -s "$work/elsewhere" "$entry/image"; expect built 1 "it follows a link to an image"
fill "$stamp"; mv "$entry" "$work/entry"; ln -s "$work/entry" "$entry"; expect built 1 "it follows a link to an entry"
fill "$other_stamp"; expect built 1 "it takes an image of another AnTT"
fill "$stamp"; echo more >> build/stage2/antt.shims; expect built 1 "it takes an image of other shims"
[ "$PWD" != "$here" ]

echo "Only --reuse-image-cache reads the image cache, and only good images."
