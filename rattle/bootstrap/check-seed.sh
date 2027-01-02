#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

# Tests how the queue finds the seed of a merge base: which changes affect the compiler, and build-seed.sh.

set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")/.."
source bootstrap/steps.sh

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "check-seed: $*" >&2; exit 1; }

# Every file that the hashes read has to count as one that affects the compiler, or a stale seed could pass for a
# new one. They read with these two commands, which record the files here.
mkdir "$work/bin"
for reader in sha256sum cat; do
  cat > "$work/bin/$reader" <<EOF
#!/bin/bash
files=()
for file; do case \$file in -*) ;; *) files+=("\$file") ;; esac; done
[ \${#files[@]} = 0 ] || realpath "\${files[@]}" >> "$work/read"
exec "$(command -v $reader)" "\$@"
EOF
  chmod +x "$work/bin/$reader"
done
: > "$work/read"
(
  export PATH=$work/bin:$PATH
  # These three are generated from other sources, and may not exist yet.
  eval "$(declare -f crates | sed '1s/crates/all_crates/')"
  crates() { all_crates "$@" | grep -vE '(cli/source-hash|proving/logic-hashes|tables/listings):'; }
  generated=$work/generated
  mkdir -p "$generated"/compiler/{backend/abi/tables/listings,proving/logic-hashes}/src
  for hash in hash_compiler hash_compiler_only hash_logic hash_image; do
    before=$(wc -l < "$work/read")
    "$hash" > /dev/null
    [ "$(wc -l < "$work/read")" -gt $((before + 100)) ] || fail "saw too few of the files that $hash reads"
  done
)
repo=$(realpath ..)
sed -E 's/^[^ ]+ +//' logic/linux/table/model.lock | sed "s|^|$repo/x86-model/|" >> "$work/read"
unmatched=0
while IFS= read -r file; do
  file=${file#"$repo/"}
  case $file in
    # The generated files, and the zero byte that hash_library.sh puts between files.
    rattle/build/*|/*) continue ;;
    rattle/library/core/src/intrinsics*) ;;
    # Seeds deliberately outlive a change to the rest of the library.
    rattle/library/*) continue ;;
  esac
  affects_compiler "$file" || { echo "  $file" >&2; unmatched=1; }
done < <(sort -u "$work/read")
[ $unmatched = 0 ] || fail "affects_compiler misses the files above, which the hashes read"

for file in rattle/compiler/lower/BUILD.bazel rattle/compiler/cli/rattle/profile.txt rattle/bazel/rust.bzl; do
  affects_compiler "$file" || fail "$file affects the compiler"
done
for file in rattle/compiler/proving/defs.bzl rattle/compiler/README.md rattle/compiler/lower/tests/a.rt \
    rattle/bootstrap/check-seed.sh rattle/library/std/src/lib.rt quest.toml; do
  ! affects_compiler "$file" || fail "$file doesn't affect the compiler"
done

# A small repository whose "compiler" lists the intrinsics that it knows. As with the real one, its source is
# compiled by the seed, so every intrinsic that core calls has to be in the seed already.
fake=$work/fake
mkdir -p "$fake/rattle"/{bootstrap,bazel,compiler/lower,library/core/src}
cp bootstrap/{build-seed,crates}.sh "$fake/rattle/bootstrap"
cp bazel/rust.bzl "$fake/rattle/bazel"
cat bootstrap/steps.sh - > "$fake/rattle/bootstrap/steps.sh" <<'EOF'
compiler_version() { echo "$(sha256sum < compiler/lower/intrinsics | cut -c 1-16) antt logic"; }
check_rattle_stamps() {
  [ $# = 3 ] && [ "$2" = "$(printf '%064d' 7)" ] && grep -qx "stamp $(cut -d ' ' -f 1 "$3")" "$1" ||
    { echo "wrong stamp" >&2; return 1; }
}
EOF
cat > "$fake/rattle/bootstrap-dev.sh" <<'EOF'
#!/bin/bash
set -euo pipefail
options=
while case "${1:-}" in --optimize|--reuse-image-cache) true ;; *) false ;; esac; do options+=" $1"; shift; done
seed=$(realpath "$1")
cd "$(dirname "$0")"
source bootstrap/steps.sh
[ -z "${RATTLE_DEV_CARGO_TARGET_DIR:-}" ] || { echo "shares a target folder"; exit 1; }
while read -r called; do
  grep -qx "$called" "$seed" || { echo "error: this calls an intrinsic that doesn't exist: $called"; exit 1; }
done < library/core/src/calls
mkdir -p build/cargo/release
printf '#!/bin/bash\necho "antt build src-%064d.x"\n' 7 > build/cargo/release/antt
chmod +x build/cargo/release/antt
{ cat compiler/lower/intrinsics; echo "stamp $(hash_compiler)"; } > build/rattle-dev
[ ! -e compiler/lower/wrong-stamp ] || echo "stamp 0" > build/rattle-dev
chmod +x build/rattle-dev
echo "built$options" >> "$BUILDS"
EOF
chmod +x "$fake/rattle/bootstrap-dev.sh"
printf 'build\n' > "$fake/.gitignore"
export BUILDS=$work/builds RATTLE_DEV_CARGO_TARGET_DIR=$work/shared
export GIT_CONFIG_GLOBAL=/dev/null GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
# A hook that runs this exports GIT_DIR, which would point these commands at the real repository.
unset $(git rev-parse --local-env-vars)
git init --quiet "$fake"
commit() { git -C "$fake" add -A; git -C "$fake" commit --quiet -m "$1"; git -C "$fake" rev-parse HEAD; }

cache=$work/cache
cd "$fake/rattle"
echo add > compiler/lower/intrinsics
echo add > library/core/src/calls
base=$(commit base)
mkdir -p "$cache"/{by-commit,base-key}
echo add > "$cache/base-key/rattle"
chmod +x "$cache/base-key/rattle"
sha256sum "$cache/base-key/rattle" | cut -d ' ' -f 1 > "$cache/base-key/rattle.sha256"
echo base-key > "$cache/by-commit/$base.key"
echo base-key > "$cache/latest-seed.key"

find_seed() { find_verified_seed_in_cache "$cache" "$1" 1; }
# build_seed COMMIT BUILDS: builds it in that many steps, and leaves the checkout as it was.
build_seed() {
  : > "$BUILDS"
  bootstrap/build-seed.sh "$cache" "$1" "$work/seed" 2> "$work/log" || { cat "$work/log" >&2; fail "can't build $1"; }
  [ "$(wc -l < "$BUILDS")" = "$2" ] || fail "$1 took $(wc -l < "$BUILDS") builds, not $2"
  clean
}
clean() {
  [ -z "$(git status --porcelain)" ] && [ "$(git worktree list | wc -l)" = 1 ] && [ -z "$(ls build)" ] ||
    fail "build-seed.sh left something behind"
}

# (a) A rule or a document leaves the ancestor's seed good.
echo x > compiler/defs.bzl; echo x > compiler/README.md
rules=$(commit rules)
[ "$(find_seed "$rules")" = "$cache/base-key/rattle" ] || fail "a .bzl file hides the ancestor's seed"

# (b) A crate's BUILD.bazel doesn't, since it orders and selects the crates.
echo 'deps = ["//compiler/base"]' > compiler/lower/BUILD.bazel
deps=$(commit deps)
! find_seed "$deps" || fail "a changed BUILD.bazel took the ancestor's seed"

# (c) One change to the compiler, which the cache lacks, is built from the ancestor, even two commits later.
echo mul >> compiler/lower/intrinsics
teach=$(commit teach)
! find_seed "$teach" || fail "a changed compiler took the ancestor's seed"
build_seed "$teach" 1
[ "$(cat "$BUILDS")" = "built --optimize" ] || fail "built a baseline seed, which compiles the next compiler slowly"
grep -qx mul "$work/seed" || fail "the seed is not of the merge base"

# (d) If the next one calls what that taught, the ancestor's compiler can't build it, so each step is built.
# The commit that calls it changes only core, so affects_compiler doesn't match it.
echo mul >> library/core/src/calls
calls=$(commit calls)
echo x > ../notes.md
after=$(commit notes)
build_seed "$after" 3
grep -qx mul "$work/seed" || fail "the seed is not of the merge base"
build_seed "$calls" 3

# Whoever needs a seed gets the commit's own, never the latest one, which here lacks mul.
: > "$BUILDS"
seed=$(source bootstrap/steps.sh; seed_for_commit "$cache" "$after" "$work/chosen" any --reuse-image-cache 2> "$work/log") || fail "no seed for $after"
[ "$seed" = "$work/chosen" ] && grep -qx mul "$seed" || fail "took another commit's seed"
[ "$(sort -u "$BUILDS")" = "built --optimize --reuse-image-cache" ] || fail "the gate's seed doesn't reuse an image"
[ "$(source bootstrap/steps.sh; seed_for_commit "$cache" "$rules" "$work/unused")" = "$cache/base-key/rattle" ] && [ ! -e "$work/unused" ] ||
  fail "built a seed that the cache has"
unknown=0000000000000000000000000000000000000000
[ "$(source bootstrap/steps.sh; seed_for_commit "$cache" "$unknown" "$work/unused" any)" = "$cache/base-key/rattle" ] ||
  fail "a first bootstrap doesn't take the latest seed"
! (source bootstrap/steps.sh; seed_for_commit "$cache" "$unknown" "$work/unused") 2> "$work/log" || fail "a batch took another commit's seed"
clean

# Each commit that teaches something is a step, however many there are before the one that calls it.
echo rem >> compiler/lower/intrinsics
commit 'teach more' > "$work/log"
echo rem >> library/core/src/calls
build_seed "$(commit 'calls more')" 4
git reset --quiet --hard "$after"

# A commit from before --optimize gets no option that it doesn't know.
sed -i '/--optimize/d' bootstrap-dev.sh
build_seed "$(commit 'old options')" 3
[ "$(tail -n 1 "$BUILDS")" = built ] || fail "an older commit got an option"
git reset --quiet --hard "$after"

# One from before `rattle version` checks its stamps in its own way.
cat >> bootstrap/steps.sh <<'EOF'
unset -f compiler_version
hash_compiler() { sha256sum < compiler/lower/intrinsics | cut -c 1-16; }
hash_logic() { echo logic; }
check_rattle_stamps() {
  [ $# = 4 ] && [ "$(cat "$3")" = logic ] && grep -qx "stamp $4" "$1" || { echo "wrong stamp" >&2; return 1; }
}
EOF
build_seed "$(commit 'old stamps')" 3
git reset --quiet --hard "$after"

# A missing step, a wrong stamp, a corrupt seed and an unknown commit all fail, and give no seed.
refuse() {
  rm -f "$work/seed"
  ! bootstrap/build-seed.sh "$cache" "$1" "$work/seed" 2> "$work/log" || fail "built a seed despite $2"
  grep -q "$3" "$work/log" || { cat "$work/log" >&2; fail "$2 gives another error"; }
  clean
}
echo div >> library/core/src/calls
refuse "$(commit 'calls unknown')" "a missing step" "can't build the seed of"
git reset --quiet --hard "$after"
touch compiler/lower/wrong-stamp
refuse "$(commit 'wrong stamp')" "a wrong stamp" "wrong stamp"
git reset --quiet --hard "$after"
echo tampered >> "$cache/base-key/rattle"
refuse "$teach" "a corrupt seed" "no first-parent ancestor"
refuse 0000000000000000000000000000000000000000 "an unknown commit" "no first-parent ancestor"

echo "The seed of a merge base is found or built."
