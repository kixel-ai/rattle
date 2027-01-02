# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# The steps of ../bootstrap.sh. A crate is named by its Bazel label, without the leading slashes.
#
# Each compiler runs under $RUN_UNDER, if that is set. That has to let it write only to its stage's folder,
# and end all of its processes before it returns.

export LC_ALL=C PATH=$PWD/build/cargo/release:$PATH CARGO_TARGET_DIR=$PWD/build/cargo
RUSTFLAGS=$(grep -o -- '-C[^"]*' bazel/rust.bzl | xargs)
export RUSTFLAGS RUSTC_WRAPPER=$PWD/bootstrap/for-musl.sh
unset CARGO_ENCODED_RUSTFLAGS
# These would choose another antt, or other limits than the compiler's.
unset ANTT TIME MAX_TYPE_DEPTH SEARCH_DEPTH MAX_MACRO_DEPTH
musl=x86_64-unknown-linux-musl
workspace=build/cargo/image
profiled=build/cargo/profiled
image=$profiled/$musl/release/image

name() {
  echo "${1##*[/:]}"
}

# Bootstrap and MIR export use the same logical paths with private generated roots.
generated=build

# The arrays that hold the crates' graph work in the Bash 3 of macOS. crates.sh has the bootstrap's crates.
no_crates() {
  crate_names=()
  crate_roots=()
  crate_edges=()
  crate_flag_values=()
  crate_flag_starts=()
  crate_flag_counts=()
}
crate() {
  crate_names+=("$1")
  crate_roots+=("$2")
  crate_edges+=("$3")
  shift 3
  crate_flag_starts+=("${#crate_flag_values[@]}")
  crate_flag_counts+=("$#")
  crate_flag_values+=("$@")
}
no_crates
source bootstrap/crates.sh

# know_crates LABEL..: takes the graph from Bazel instead, unless crates.sh has all of these.
know_crates() {
  local label lines
  for label; do
    crate_index "$label" > /dev/null || {
      lines=$(bootstrap/list-crates.sh "$@") || return 1
      no_crates
      eval "$lines"
      return 0
    }
  done
}

crate_index() {
  local wanted=$1 index
  for ((index = 0; index < ${#crate_names[@]}; index++)); do
    [ "${crate_names[$index]}" = "$wanted" ] && { printf '%s\n' "$index"; return 0; }
  done
  return 1
}

root() {
  local index file
  index=$(crate_index "$1") || { echo "unknown bootstrap crate: $1" >&2; return 1; }
  file=${crate_roots[$index]}
  case "$file" in
    build/*) printf '%s/%s\n' "$generated" "${file#build/}" ;;
    *) printf '%s\n' "$file" ;;
  esac
}

# Prints one on each line.
dependencies() {
  local index dependency
  index=$(crate_index "$1") || { echo "unknown bootstrap crate: $1" >&2; return 1; }
  for dependency in ${crate_edges[$index]}; do echo "$dependency"; done
}

# Lists a crate and all those below it, each after its dependencies.
crates() (
  seen=()
  seen_crate() {
    local wanted=$1 item
    for item in "${seen[@]}"; do [ "$item" = "$wanted" ] && return 0; done
    return 1
  }
  visit() {
    local dependency below
    seen+=("$1")
    below=$(dependencies "$1") || return 1
    for dependency in $below; do
      seen_crate "$dependency" || visit "$dependency" || return 1
    done
    echo "$1"
  }
  visit "$1"
)

# Fails if Cargo has put into this lock file a crate from outside that antt's lacks.
require_same_crates() {
  awk 'NR == FNR { known[$0]; next } /^(source|checksum) / && !($0 in known) { print; found = 1 } END { exit found }' \
    ../antt/Cargo.lock "$1" >&2 || { echo "error: $1 has crates that antt's lock file lacks" >&2; exit 1; }
}

# build_antt OPTION... Cargo runs in antt's folder, which chooses the toolchain.
# Its copy of antt's lock file changes only in the allocator. Run with a clean
# environment so ambient CARGO_PROFILE_* variables cannot drift ANTT_SOURCE_STAMP.
build_antt() {
  install -D -m 644 ../antt/Cargo.lock build/cargo/antt/Cargo.lock
  env -i -C ../antt LC_ALL=C PATH="$PATH" HOME="$HOME" \
    ${CARGO_HOME:+"CARGO_HOME=$CARGO_HOME"} ${RUSTUP_HOME:+"RUSTUP_HOME=$RUSTUP_HOME"} \
    CARGO_TARGET_DIR="$CARGO_TARGET_DIR" ${CARGO_BUILD_JOBS:+"CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"} \
    RUSTFLAGS="$RUSTFLAGS" RUSTC_WRAPPER="$RUSTC_WRAPPER" \
    cargo build --release --package antt --target $musl "$@" \
    --config "resolver.lockfile-path='$PWD/build/cargo/antt/Cargo.lock'" \
    --config "patch.crates-io.mimalloc.path='$PWD/bootstrap/image/for-antt'"
  require_same_crates build/cargo/antt/Cargo.lock
  install -D build/cargo/$musl/release/antt build/cargo/release/antt
}

hash_antt() (
  cd ../antt
  { printf '%s\0' Cargo.toml Cargo.lock; find crates kernels \( -name '*.rs' -o -name '*.antt' -o -name Cargo.toml -o -name Cargo.lock \) -print0; } |
    xargs -0 sha256sum -- | LC_ALL=C sort | sha256sum | cut -d' ' -f1
)

# Verify a single cached plain file + SHA-256 sidecar inside ENTRY fail-closed.
# Checks plain files inline (rather than calling require_plain_files which exits) so an
# incomplete or half-pruned cache entry counts cleanly as a cache miss.
verify_cached_file() {
  local entry=$1 file=$2 cached_sha actual_sha
  [ -d "$entry" ] && [ ! -L "$entry" ] || return 1
  [ -f "$entry/$file" ] && [ ! -L "$entry/$file" ] || return 1
  [ -f "$entry/$file.sha256" ] && [ ! -L "$entry/$file.sha256" ] || return 1
  cached_sha=$(cat "$entry/$file.sha256")
  [[ "$cached_sha" =~ ^[[:xdigit:]]{64}$ ]] || return 1
  actual_sha=$(sha256sum "$entry/$file" | cut -d' ' -f1)
  [ "$cached_sha" = "$actual_sha" ]
}

# Atomically publish a single file + SHA-256 sidecar under DIR/KEY. Skips cleanly if RO.
store_cached_file() {
  local dir=$1 key=$2 src=$3 file=$4 mode=${5:-644}
  mkdir -p "$dir" 2>/dev/null || true
  [ -d "$dir" ] && [ -w "$dir" ] || return 0
  local entry="$dir/$key" tmp sha
  if verify_cached_file "$entry" "$file"; then
    return 0
  fi
  [ -e "$entry" ] && rm -rf "$entry" 2>/dev/null || true
  sha=$(sha256sum "$src" | cut -d' ' -f1)
  tmp=$(mktemp -d "$dir/.cache.XXXXXX")
  install -m "$mode" "$src" "$tmp/$file"
  printf '%s\n' "$sha" > "$tmp/$file.sha256"
  mv --no-clobber --no-target-directory "$tmp" "$entry" 2>/dev/null || verify_cached_file "$entry" "$file" || true
  rm -rf "$tmp"
}

# Lay out the shared dev Cargo workspace (both `antt-dev` and `image` share it so `antt-elab`
# compiles once instead of twice, and `sync_file` keeps mtimes stable for incremental builds).
lay_out_dev_workspace() {
  local dir=$1 tmp
  mkdir -p "$dir"
  for f in bootstrap/image/*.rs; do
    sync_file "$f" "$dir/$(basename "$f")" 644
  done
  sync_file ../antt/Cargo.lock "$dir/Cargo.lock" 644
  ln -sfn ../../../../antt "$dir/antt"
  ln -sfn ../../../compiler/antt-facade "$dir/facade"

  tmp=$(mktemp)
  awk '
    /^\[dependencies\]/ {
      print
      print "antt-cli = { path = \"antt/crates/antt-cli\" }"
      next
    }
    /^\[\[bin\]\]/ {
      print "[[bin]]"
      print "name = \"antt-dev\""
      print "path = \"antt_dev.rs\""
      print ""
    }
    { print }
  ' bootstrap/image/Cargo.toml > "$tmp"
  sync_file "$tmp" "$dir/Cargo.toml" 644

  cat > "$tmp" <<'EOF'
// SPDX-License-Identifier: Apache-2.0
// Dev-only antt CLI built in the same workspace as image so antt-elab compiles once.

mod allocator;
#[cfg(target_arch = "x86_64")]
mod memory;

#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;

fn main() -> std::process::ExitCode {
    antt_cli::run(None)
}
EOF
  sync_file "$tmp" "$dir/antt_dev.rs" 644
  rm -f "$tmp"
}

# Hash every input that can change the incremental `antt-dev` CLI binary.
hash_antt_dev_inputs() {
  {
    rustc -vV
    printf 'RUSTFLAGS=%s\n' "$RUSTFLAGS"
    {
      find -L ../antt/crates ../antt/kernels compiler/antt-facade bootstrap/image ! -type d -print0
      find ../antt -maxdepth 1 -name 'Cargo.*' -print0
      printf '%s\0' ../antt/rust-toolchain.toml bootstrap/for-musl.sh bootstrap/steps.sh bazel/rust.bzl
    } | LC_ALL=C sort -zu | xargs -0 sha256sum
  } | sha256sum | cut -d' ' -f1
}

# Ensure locked crates from ../antt/Cargo.lock are present in the local Cargo cache
# before invoking cargo_in_workspace --offline (zero network if already populated).
fetch_antt_crates() {
  env -i -C ../antt LC_ALL=C PATH="$PATH" HOME="$HOME" \
    ${CARGO_HOME:+"CARGO_HOME=$CARGO_HOME"} ${RUSTUP_HOME:+"RUSTUP_HOME=$RUSTUP_HOME"} \
    cargo fetch --locked --offline --target $musl >/dev/null 2>&1 || \
  env -i -C ../antt LC_ALL=C PATH="$PATH" HOME="$HOME" \
    ${CARGO_HOME:+"CARGO_HOME=$CARGO_HOME"} ${RUSTUP_HOME:+"RUSTUP_HOME=$RUSTUP_HOME"} \
    cargo fetch --locked --target $musl
}

# Build (or reuse from RATTLE_COMPILER_CACHE/antt-dev or RATTLE_DEV_CACHE/antt-dev) the
# incremental `antt-dev` CLI into build/cargo/release/antt. Produces the same ANTT_SOURCE_STAMP
# as build_antt while avoiding duplicate antt-elab builds and giving library-only PRs <1s antt
# provisioning from a trusted read-only compiler cache. Never writes to RATTLE_COMPILER_CACHE
# (which is published exclusively by publish_compiler_cache after 5-stage verification).
build_antt_dev() {
  local dev_workspace=build/cargo/dev-image
  local dev_target=${RATTLE_DEV_CARGO_TARGET_DIR:-$PWD/build/cargo/dev}
  dev_target=$(realpath -m "$dev_target")
  local compiler_cache="" dev_cache="" cache_key=""
  [ -n "${RATTLE_COMPILER_CACHE:-}" ] && compiler_cache=$(realpath -m "$RATTLE_COMPILER_CACHE")
  [ -n "${RATTLE_DEV_CACHE:-}" ] && dev_cache=$(realpath -m "$RATTLE_DEV_CACHE")
  if [ -n "$compiler_cache" ] || [ -n "$dev_cache" ]; then
    cache_key=$(hash_antt_dev_inputs)
    if [ -n "$compiler_cache" ] && verify_cached_file "$compiler_cache/antt-dev/$cache_key" antt; then
      sync_file "$compiler_cache/antt-dev/$cache_key/antt" build/cargo/release/antt 755
      return 0
    fi
    if [ -n "$dev_cache" ] && verify_cached_file "$dev_cache/antt-dev/$cache_key" antt; then
      sync_file "$dev_cache/antt-dev/$cache_key/antt" build/cargo/release/antt 755
      return 0
    fi
  fi
  local jobs=${CARGO_BUILD_JOBS:-$(../scripts/build-jobs.sh 6)}
  local fast=(--config profile.release.lto=false --config profile.release.codegen-units=16 --config profile.release.incremental=true)
  echo "Building incremental antt-dev (CARGO_BUILD_JOBS=$jobs)"
  fetch_antt_crates
  lay_out_dev_workspace "$dev_workspace"
  mkdir -p "$dev_target"
  cargo_in_workspace "$dev_workspace" "$dev_target" CARGO_BUILD_JOBS="$jobs" -- \
    "${fast[@]}" --offline --bin antt-dev -- -Clink-arg=--build-id=sha1
  sync_file "$dev_target/$musl/release/antt-dev" build/cargo/release/antt 755
  if [ -n "$dev_cache" ] && [ -n "$cache_key" ]; then
    store_cached_file "$dev_cache/antt-dev" "$cache_key" "$dev_target/$musl/release/antt-dev" antt 755
  fi
}

# hash_dev_image baseline|optimize: hashes the inputs of a 1-stage compiler's image and driver, and how its crates
# were compiled, so that neither kind of build/rattle-dev passes for the other.
hash_dev_image() {
  case "${1:-}" in baseline|optimize) ;; *) echo "error: hash_dev_image needs a mode" >&2; return 2 ;; esac
  {
    echo "$1"
    hash_image
    sha256sum bootstrap-dev.sh
  } | sha256sum | cut -d' ' -f1
}

# The three generated crates and the stamps that the Bazel rules compute independently. Always runs
# `antt nf` fresh, and leaves an unchanged file's mtime alone for incremental builds.
generate_sources() {
  mkdir -p "$generated"
  hash_antt > "$generated/antt.hash"
  local version tmp
  version=$(antt --version)
  [[ $version == *" sources $(cat "$generated/antt.hash")" ]] || {
    echo "error: stale antt. Build antt from ../antt before generating compiler sources." >&2
    return 1
  }
  tmp=$(mktemp)
  {
    cat compiler/backend/abi/tables/listings/line.rt
    antt nf --whole --no-cache compiler/backend/abi/tables/assembly/src/Print.antt text | tr -d '"'
  } > "$tmp"
  sync_file "$tmp" "$generated/compiler/backend/abi/tables/listings/src/lib.rt"
  hash_logic | compiler/proving/logic-hashes/quote.sh > "$tmp"
  sync_file "$tmp" "$generated/compiler/proving/logic-hashes/src/lib.rt"
  compiler_version | compiler/cli/source-hash/quote.sh > "$tmp"
  sync_file "$tmp" "$generated/compiler/cli/source-hash/src/lib.rt"
  rm -f "$tmp"
}

# Prints what `rattle version` of a fresh compiler does. generate_sources has to have run, and AnTT and the logic
# are hashed again, so that a change since then shows.
compiler_version() {
  local crate folders=(compiler/antt-facade "$generated/compiler/backend/abi/tables/listings/src" "$generated/compiler/proving/logic-hashes/src") files=()
  for crate in $(crates compiler/cli/rattle); do
    [ "$crate" = compiler/cli/source-hash:compiler_source ] || folders+=("$(dirname "$(root "$crate")")")
  done
  # Bazel's depsets remove duplicate generated files.  The generated crates are
  # also reachable through the graph, so keep the bootstrap input set unique
  # before hashing it.  Source paths in this repository contain no newlines.
  find "${folders[@]}" \( -name '*.rt' -o -name '*.rs' \) -print | LC_ALL=C sort -u > "$generated/compiler.files"
  while IFS= read -r file; do files+=("$file"); done < "$generated/compiler.files"
  hash_antt > "$generated/antt.hash"
  hash_logic > "$generated/stated_logic.hashes"
  bazel/hash_compiler.sh "$generated/antt.hash" "$generated/stated_logic.hashes" "${files[@]}"
}

# Every stage puts this hash in the files that it writes.
hash_compiler() {
  compiler_version | cut -d' ' -f1
}

# Hash only compiler/* crates (plus library/core/src/intrinsics.rt, excluding other library/*
# and cli/source-hash), so pure non-intrinsic library/* edits can reuse a verified compiler
# binary from RATTLE_COMPILER_CACHE/by-compiler without bootstrapping. It has 16 digits, as hash_compiler's: a
# cache key joins it to three whole hashes, and a file's name can have only 255 bytes.
hash_compiler_only() {
  local crate folders=()
  for crate in $(crates compiler/cli/rattle | grep -v cli/source-hash | grep -v '^library/'); do
    folders+=("$(dirname "$(root "$crate")")")
  done
  bash bazel/hash_sources.sh $(find "${folders[@]}" -name '*.rt') library/core/src/intrinsics.rt | cut -c1-16
}

# Copy SRC to DST only when contents differ, keeping mtime stable for incremental Cargo builds.
sync_file() {
  local src=$1 dst=$2 mode=${3:-644}
  if [ -f "$dst" ] && [ ! -L "$dst" ] && cmp -s "$src" "$dst"; then
    return 0
  fi
  local dir tmp
  dir=$(dirname "$dst")
  mkdir -p "$dir"
  tmp=$(mktemp "$dir/.sync.XXXXXX")
  install -m "$mode" "$src" "$tmp"
  mv -T "$tmp" "$dst"
}

# Atomically install an executable binary from SRC to DST.
install_atomic() {
  local src=$1 dst=$2 dir tmp
  dir=$(dirname "$dst")
  mkdir -p "$dir"
  tmp=$(mktemp "$dir/.install.XXXXXX")
  install -m 755 "$src" "$tmp"
  mv -T "$tmp" "$dst"
}

# Verify a RATTLE_COMPILER_CACHE entry's plain files and SHA-256 sidecar fail-closed.
verify_cached_rattle() {
  local entry=$1 cached_sha actual_sha
  [ -d "$entry" ] && [ ! -L "$entry" ] || return 1
  [ -f "$entry/rattle" ] && [ ! -L "$entry/rattle" ] || return 1
  [ -f "$entry/rattle.sha256" ] && [ ! -L "$entry/rattle.sha256" ] || return 1
  cached_sha=$(cat "$entry/rattle.sha256")
  [[ "$cached_sha" =~ ^[[:xdigit:]]{64}$ ]] || return 1
  actual_sha=$(sha256sum "$entry/rattle" | cut -d' ' -f1)
  [ "$cached_sha" = "$actual_sha" ]
}

# Verify that COMPILER embeds the AnTT build stamp EXPECTED_ANTT, and that its `rattle version` is what the file
# EXPECTED_VERSION has. With `library-only`, the compiler's own hash may differ, for a compiler that the caller
# found by hash_compiler_only: only its AnTT and logic then have to be the checkout's.
check_rattle_stamps() {
  local compiler=$1 expected_antt=$2 expected_version=$3 scope=${4:-exact} expected actual
  [ -x "$compiler" ] || { echo "error: $compiler is missing or not executable" >&2; return 1; }
  if [ -z "$expected_antt" ] || ! grep -aFq "$expected_antt" "$compiler"; then
    echo "error: $compiler has no AnTT source hash matching ${expected_antt:-<missing>}" >&2
    return 1
  fi
  expected=$(cat "$expected_version")
  actual=$("$compiler" version 2> /dev/null) || actual=
  [[ "$expected" =~ ^[a-f0-9]{16}\ [a-f0-9]{64}\ [a-f0-9]{64}$ && "$actual" =~ ^[a-f0-9]{16}\ [a-f0-9]{64}\ [a-f0-9]{64}$ ]] || {
    echo "error: $compiler has the stamps '${actual:-<missing>}', expected '$expected'" >&2
    return 1
  }
  case "$scope" in
    exact) ;;
    library-only) expected=${expected#* } actual=${actual#* } ;;
    *) echo "error: unknown stamp scope $scope" >&2; return 1 ;;
  esac
  [ "$actual" = "$expected" ] || {
    echo "error: $compiler has compiler, AnTT or logic stamps from a different tree ($actual), expected $expected" >&2
    return 1
  }
}

# Whether a change to FILE, a path from the repository's root, can change the compiler that a seed builds. It has
# to cover all that hash_compiler_only, hash_logic and hash_image read, which check-seed.sh tests. BUILD.bazel
# counts, since crates.sh repeats its deps and options. Other library sources don't: they change no intrinsic that a seed knows.
affects_compiler() {
  case "$1" in
    antt/crates/*|antt/kernels/*|antt/Cargo.*|antt/rust-toolchain.toml|\
    rattle/compiler/antt-facade/*|rattle/compiler/backend/abi/tables/assembly/*|rattle/compiler/backend/abi/tables/listings/*|\
    rattle/bootstrap.sh|rattle/bootstrap/crates.sh|rattle/bootstrap/steps.sh|rattle/bootstrap/for-musl.sh|rattle/bootstrap/image/*|\
    rattle/bazel/rust.bzl|rattle/bazel/BUILD.bazel|rattle/bazel/hash_*.sh|rattle/library/core/src/intrinsics*)
      return 0 ;;
    *.md|rattle/compiler/*.bzl|rattle/compiler/*/tests/*) return 1 ;;
    x86-model/x86/lean/*|x86-model/x86-user/lean/*|x86-model/x86-run/*|x86-model/x86-demo/*|x86-model/x86-examples/*)
      return 1 ;;
    antt/lib/*|antt/port/*|antt/third_party/*|rattle/compiler/*|rattle/logic/*|rattle/third_party/*|x86-model/*)
      return 0 ;;
  esac
  return 1
}

# Returns 0 if a file that changed between ANC and COMMIT_SHA affects the compiler, or if the diff fails.
commit_diff_changes_compiler() {
  local anc=$1 commit_sha=$2 diff_out f
  # Unquoted names, since a quoted one would match no pattern above.
  diff_out=$(git -c core.quotePath=false diff --no-renames --name-only "$anc" "$commit_sha" 2>/dev/null) || return 0
  while IFS= read -r f; do
    ! affects_compiler "$f" || return 0
  done <<< "$diff_out"
  return 1
}

# Prints the verified compiler that CACHE_ROOT records for exactly COMMIT_SHA.
cached_seed_of_commit() {
  local cache_root=$1 pointer=$1/by-commit/$2.key key
  [ -f "$pointer" ] && [ ! -L "$pointer" ] || return 1
  key=$(head -n 1 "$pointer" | tr -d '\r\n')
  [ -n "$key" ] && [[ "$key" != */* ]] && verify_cached_rattle "$cache_root/$key" || return 1
  printf '%s\n' "$cache_root/$key/rattle"
}

# Prints "COMMIT SEED" for the nearest first-parent ancestor of COMMIT_SHA, or itself, with a verified seed.
nearest_cached_seed() {
  local cache_root=$1 commits commit seed
  commits=$(git rev-list --first-parent -n 64 "$2" 2>/dev/null) || return 1
  while IFS= read -r commit; do
    if seed=$(cached_seed_of_commit "$cache_root" "$commit"); then
      printf '%s %s\n' "$commit" "$seed"
      return 0
    fi
  done <<< "$commits"
  return 1
}

# Locate a verified seed binary in CACHE_ROOT. When COMMIT_SHA is given, checks
# by-commit/<COMMIT_SHA>.key first, then walks compiler-equivalent first-parent ancestors
# (so non-compiler commits on main reuse their ancestor's verified seed). When REQUIRE_COMMIT=1,
# refuses to cross a compiler-changing commit or fall back to an unrelated seed.
find_verified_seed_in_cache() {
  local cache_root=$1 commit_sha=${2:-} require_commit=${3:-0} key entry seed nearest
  [ -d "$cache_root" ] || return 1
  if [ -n "$commit_sha" ] && [[ "$commit_sha" =~ ^[[:xdigit:]]{40}$ ]]; then
    # The commit's object may be missing, though the cache has its seed.
    if seed=$(cached_seed_of_commit "$cache_root" "$commit_sha"); then
      printf '%s\n' "$seed"
      return 0
    fi
    if nearest=$(nearest_cached_seed "$cache_root" "$commit_sha") &&
       ! commit_diff_changes_compiler "${nearest%% *}" "$commit_sha"; then
      printf '%s\n' "${nearest#* }"
      return 0
    fi
    if [ "$require_commit" = 1 ]; then
      return 1
    fi
  elif [ "$require_commit" = 1 ]; then
    return 1
  fi
  if [ -f "$cache_root/latest-seed.key" ] && [ ! -L "$cache_root/latest-seed.key" ]; then
    key=$(head -n 1 "$cache_root/latest-seed.key" | tr -d '\r\n')
    if [ -n "$key" ] && [[ "$key" != */* ]] && verify_cached_rattle "$cache_root/$key"; then
      printf '%s\n' "$cache_root/$key/rattle"
      return 0
    fi
  fi
  while IFS= read -r entry; do
    [ -n "$entry" ] || continue
    case "$(basename "$entry")" in
      .*|by-compiler|by-commit|antt-dev|image) continue ;;
    esac
    if verify_cached_rattle "$entry"; then
      printf '%s\n' "$entry/rattle"
      return 0
    fi
  done < <(find "$cache_root" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\n' 2>/dev/null | sort -rn | cut -d' ' -f2-)
  return 1
}

# Record by-commit/<HEAD>.key (on a clean checkout) and publish build/cargo/release/antt
# into CACHE_ROOT/antt-dev for read-only queue consumers. Skips cleanly if CACHE_ROOT is read-only.
record_compiler_cache_commit() {
  local cache_root=$1 full_key=$2 tmp
  [ -d "$cache_root" ] && [ -w "$cache_root" ] || return 0
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1 &&
     git diff --quiet HEAD -- 2>/dev/null && git diff --cached --quiet HEAD -- 2>/dev/null; then
    local head_sha
    head_sha=$(git rev-parse HEAD 2>/dev/null || true)
    if [[ "$head_sha" =~ ^[[:xdigit:]]{40}$ ]]; then
      mkdir -p "$cache_root/by-commit"
      tmp=$(mktemp "$cache_root/by-commit/.commit.XXXXXX")
      printf '%s\n' "$full_key" > "$tmp"
      mv -T "$tmp" "$cache_root/by-commit/$head_sha.key"
    fi
  fi
  if [ -x build/cargo/release/antt ]; then
    local antt_key
    antt_key=$(hash_antt_dev_inputs)
    store_cached_file "$cache_root/antt-dev" "$antt_key" build/cargo/release/antt antt 755
  fi
  tmp=$(mktemp "$cache_root/.latest-seed.XXXXXX")
  printf '%s\n' "$full_key" > "$tmp"
  mv -T "$tmp" "$cache_root/latest-seed.key"
}

# seed_for_commit CACHE_ROOT COMMIT OUTPUT [any] [--reuse-image-cache]: prints the path of a seed that builds on COMMIT.
# It is the cache's, if that has COMMIT's compiler, or is built at OUTPUT from the nearest ancestor's. The newest seed
# of another commit could lack what COMMIT's library calls. `any` takes that one only if the cache has no ancestor's
# to build from. build-seed.sh gets the last option.
seed_for_commit() {
  local option any=0 flags=()
  for option in "${@:4}"; do
    case "$option" in
      any) any=1 ;;
      --reuse-image-cache) flags=("$option") ;;
      *) echo "error: unknown option $option" >&2; return 2 ;;
    esac
  done
  find_verified_seed_in_cache "$1" "$2" 1 && return 0
  if nearest_cached_seed "$1" "$2" > /dev/null; then
    bootstrap/build-seed.sh "${flags[@]}" "$1" "$2" "$3" >&2 || return 1
    printf '%s\n' "$3"
  elif [ $any = 1 ]; then
    find_verified_seed_in_cache "$1" "$2" 0
  else
    echo "error: $1 has no seed of ${2:-<no commit>} or of its ancestors" >&2
    return 1
  fi
}

# publish_compiler_cache CACHE_ROOT COMPILER FULL_KEY COMPILER_ONLY_KEY IMAGE_KEY IMAGE
# Atomically publish a verified stage4==stage5 compiler and its image under full, compiler-only, and
# (when built from a clean commit) by-commit keys, plus the matching antt binary for read-only
# queue consumers. Skips cleanly if CACHE_ROOT is mounted read-only.
publish_compiler_cache() {
  local cache_root=$1 compiler=$2 full_key=$3 compiler_only_key=$4
  mkdir -p "$cache_root" 2>/dev/null || true
  if [ ! -d "$cache_root" ] || [ ! -w "$cache_root" ]; then
    echo "note: RATTLE_COMPILER_CACHE ($cache_root) is not writable; skipping publish" >&2
    return 0
  fi
  local sha tmp entry
  sha=$(sha256sum "$compiler" | cut -d' ' -f1)
  for pair in "$cache_root|$full_key" "$cache_root/by-compiler|$compiler_only_key"; do
    local dir=${pair%|*} key=${pair#*|}
    [ -n "$key" ] || continue
    mkdir -p "$dir"
    entry="$dir/$key"
    if ! verify_cached_rattle "$entry"; then
      [ -e "$entry" ] && rm -rf "$entry" 2>/dev/null || true
      tmp=$(mktemp -d "$dir/.rattle.XXXXXX")
      install -m 755 "$compiler" "$tmp/rattle"
      printf '%s\n' "$sha" > "$tmp/rattle.sha256"
      # Another worktree may have published this key while we were building.
      mv --no-clobber --no-target-directory "$tmp" "$entry" || true
      rm -rf "$tmp"
      verify_cached_rattle "$entry" || { echo "error: could not publish $entry" >&2; return 1; }
    fi
  done
  store_cached_file "$cache_root/image" "$5" "$6" image 755
  record_compiler_cache_commit "$cache_root" "$full_key"
}

# Hash every input that can change the static AnTT image or its link into rattle. Keep this
# deliberately broader than Cargo's source stamp so a cache entry cannot outlive a build input.
hash_image() {
  {
    # Some sources, including bootstrap/image/memory.rs, point into third_party.
    find -L ../antt/crates ../antt/kernels compiler/antt-facade bootstrap/image \
      compiler/backend/abi/tables/assembly compiler/backend/abi/tables/listings \
      ! -type d -print0
    find ../antt -maxdepth 1 -name 'Cargo.*' -print0
    printf '%s\0' ../antt/rust-toolchain.toml bootstrap/for-musl.sh bootstrap.sh bootstrap/{crates,steps}.sh \
      bazel/rust.bzl compiler/cli/rattle/profile.txt
  } | LC_ALL=C sort -zu | xargs -0 sha256sum | sha256sum | cut -d' ' -f1
}

# The license header of a file of the model of x86, if it has one. The locks' sums leave it out, so it has only comments.
model_header() {
  awk '(NR == 1 && !/^-- Copyright /) || !/^--( [^\r]*)?$/ { exit }
    { header = header $0 "\n" }
    /^-- (SPDX-License-Identifier: |Modified by )/ { printf "%s", header; exit }' "${X86_MODEL:-../x86-model}/$1"
}

model_body() {
  tail -n +$(($(model_header "$1" | wc -l) + 1)) "${X86_MODEL:-../x86-model}/$1"
}

# write_call_table FOLDER. It has to write the same modules as logic/linux/table/call_table.bzl,
# so it keeps their license headers beside that folder, in HEADERS.
write_call_table() {
  local sum file module parent part
  while read -r sum file; do
    module=${file#*/*/*/}
    mkdir -p "$(dirname "$1/$module")"
    { echo "$module:"; model_header "$file"; echo; } >> "$1/../HEADERS"
    model_body "$file" > "$1/$module"
    echo "$sum  $1/$module" | sha256sum --check --status ||
      { echo "$file in the model of x86 differs from logic/linux/table/model.lock" >&2; exit 1; }
    sed -Ei 's/\bX86(User)?\.([A-Z])/RattleCallTable.\2/g' "$1/$module"
  done < logic/linux/table/model.lock

  for module in $(cut -d / -f 4- logic/linux/table/model.lock); do
    parent=$1
    for part in $(tr / ' ' <<< "${module%.antt}"); do
      [ -e "$parent.antt" ] || grep -qsx "pub mod $part" "$parent/Lib.antt" || echo "pub mod $part" >> "$parent/Lib.antt"
      parent+=/$part
    done
  done
}

# Lists the libraries of //bazel:stated_logic with their hashes. It fails if it finds none.
hash_logic() {
  rm -rf "$generated/call-table"
  write_call_table "$generated/call-table/src"

  sed -En '/name = "(compiler|stated)_logic"/,/^\)/ s|.*"//(.*)": "(.*)",|\1 \2|p' bazel/BUILD.bazel | grep . |
    sed 's|^antt:std|antt/lib|; s|^antt:native|antt/lib/native|; s|^antt:reals|antt/lib/reals|; s|^antt:|antt/port/|' |
    while read -r folder library; do
      [ "$folder" != logic/linux/table ] || folder=$generated/call-table
      files=$(find -L "$folder/src" -name '*.antt' -printf '%P\n' | sort)
      bash bazel/hash_library.sh "$library" "$folder/src" $files
    done
}

# hash_pgo_image_inputs SHIMS IMPORTS STAMP: names the image that build_image makes of these.
hash_pgo_image_inputs() {
  require_plain_files "$1" "$2"
  {
    # Cargo builds the image in this folder, whose rust-toolchain.toml chooses the compiler.
    (cd ../antt && rustc -vV)
    printf 'RUSTFLAGS=%s\nSTAMP=%s\n' "$RUSTFLAGS" "$3"
    hash_image
    sha256sum < "$1"
    sha256sum < "$2"
  } | sha256sum | cut -d' ' -f1
}

# take_cached_image CACHE_ROOT KEY STAMP OUTPUT. It fails, and leaves no OUTPUT, unless the entry is intact and has
# AnTT's source stamp. It checks its own copy, so the entry can't change in between.
take_cached_image() {
  local entry=$1/image/$2 output=$4
  rm -f "$output"
  [ -n "$3" ] && verify_cached_file "$entry" image || return 1
  install_atomic "$entry/image" "$output"
  if [ "$(sha256sum < "$output" | cut -d' ' -f1)" = "$(cat "$entry/image.sha256")" ] && grep -aFq "$3" "$output"; then
    return 0
  fi
  rm -f "$output"
  return 1
}

# compile_with_antt OUTPUT. Each job takes up to 4 GiB.
compile_with_antt() {
  local crate dependency fit
  for crate in $(crates compiler/cli/bootstrap); do
    echo "$(name "$crate") $PWD/$(root "$crate")" $(for dependency in $(dependencies "$crate"); do name "$dependency"; done)
  done > "$1.crates"

  fit=$(awk '/^MemAvailable/ { print ($2 < 4.3e6 ? 1 : int($2 / 4.3e6)) }' /proc/meminfo)
  JOBS=${JOBS:-$((fit < $(nproc) ? fit : $(nproc)))} WORK=$PWD/$1.work SKIPPED=$PWD/bootstrap/skipped UNCOMPILED=$PWD/bootstrap/uncompiled \
    reference/stage0/stage0.sh --unproved "$1.crates" "$1"
}

# A compiler may be hostile, so a link or a folder that it left is never moved, copied or followed.
require_plain_files() {
  local file
  for file; do
    [ -f "$file" ] && [ ! -L "$file" ] || { echo "error: $file is not a plain file" >&2; exit 1; }
  done
}

# A supplied seed may predate the flag on these steps. Probe once before starting
# any jobs. The small bootstrap compiler prints its usage on stderr and exits 1.
unproved_options() {
  local usage status=0
  usage=$(${RUN_UNDER:-} "$1" object --help 2>&1) || status=$?
  case "$usage" in
    *'--unproved                required by build, link, mir and object'*) unproved=(--unproved) ;;
    *'--unproved                allow an executable with no verdict; build and link require this'*) unproved=() ;;
    *) echo "error: unrecognized compiler usage from $1 (status $status)" >&2; return 1 ;;
  esac
}

# step COMPILER FOLDER CRATE STEP ARGUMENT..
step() {
  local options=()
  if [[ $3 == */* ]]; then
    local index start count
    index=$(crate_index "$3") || { echo "unknown bootstrap crate: $3" >&2; return 1; }
    start=${crate_flag_starts[$index]}
    count=${crate_flag_counts[$index]}
    options=("${crate_flag_values[@]:start:count}")
  fi
  case "$4" in mir|object) options+=("${unproved[@]}") ;; esac
  ${RUN_UNDER:-} "$1" "$4" "${options[@]}" --library-crates core,os,access,heap,global,alloc,std \
    --crate-name "$(name "$3")" --output "$2/$(name "$3").$4" "${@:5}"
}

# source_step COMPILER FOLDER CRATE STEP
source_step() {
  local dependency options=()
  for dependency in $(dependencies "$3"); do
    dependency=$2/$(name "$dependency")
    options+=(--interface "$dependency.interface" --codegen-interface "$dependency.codegen-interface")
  done
  [ "$4" != object ] || options+=(--baseline)
  step "$@" "${options[@]}" "$(root "$3")"
}

# run_job COMMAND..: starts it among the caller's `jobs`, once fewer than CRATE_JOBS of those run.
run_job() {
  [ ${#jobs[@]} -lt "${CRATE_JOBS:-$(nproc)}" ] || { wait "${jobs[0]}"; jobs=("${jobs[@]:1}"); }
  "$@" &
  jobs+=($!)
}

# compile COMPILER FOLDER CRATE [STEP]. Each crate waits only for the interfaces of those before it.
compile() {
  local crate job jobs=()
  unproved_options "$1"
  for crate in $(crates "$3"); do
    echo "  $(name "$crate")"
    run_job source_step "$1" "$2" "$crate" "${4:-object}"
    source_step "$1" "$2" "$crate" interface &
    source_step "$1" "$2" "$crate" codegen-interface
    wait $!
  done
  for job in "${jobs[@]}"; do wait "$job"; done
}

# compile_with_prover COMPILER FOLDER. It also writes the two files that the image needs.
compile_with_prover() {
  compile "$@" compiler/cli/rattle
  source_step "$@" compiler/antt shims
  step "$@" rattle imports "$2"/*.object
}

# optimize COMPILER FOLDER [-O3]. It compiles the whole compiler, by default as a dev build.
optimize() {
  local crate job jobs=()
  compile "$1" "$2" compiler/cli/rattle bodies

  for crate in $(crates compiler/cli/rattle); do
    run_job optimize_crate "$1" "$2" "$crate" "${@:3}"
  done
  for job in "${jobs[@]}"; do wait "$job"; done
}

# optimize_crate COMPILER FOLDER CRATE [-O3]. A crate may inline any function below it.
optimize_crate() {
  local below inputs=() own=$2/${3##*[/:]}
  for below in $(crates "$3" | sed '$d'); do
    inputs+=("$2/${below##*[/:]}.bodies")
  done
  step "$1" "$2" "$3" object "${@:4}" "$own.bodies" "${inputs[@]}" 2>&1 | sed '/no theorem covers it/d' >&2
}

# Cargo hashes a crate's path into its symbols, and that path is relative only inside the workspace.
# So this links antt into one. The lock file gives it the same versions of crates as antt has.
lay_out_image() {
  mkdir -p $workspace
  install -m 644 bootstrap/image/{Cargo.toml,*.rs} ../antt/Cargo.lock $workspace
  ln -sfn ../../../../antt $workspace/antt
  ln -sfn ../../../compiler/antt-facade $workspace/facade
}

# From stage 2 on they share one image. So that everyone's is the same, it gets none of the caller's
# variables. Cargo still reads its configuration files.
# With REUSE_IMAGE_CACHE=1, which only --reuse-image-cache sets, it takes a verified image from there.
build_image() {
  local hash
  require_plain_files build/stage2/{antt.shims,rattle.imports}
  image_key=$(hash_pgo_image_inputs build/stage2/{antt.shims,rattle.imports} "$stamp")
  if [ "$REUSE_IMAGE_CACHE" = 1 ] && take_cached_image "$(realpath -m "$RATTLE_COMPILER_CACHE")" "$image_key" "$stamp" build/cargo/reused-image; then
    # Outside the stages' folders, where the compilers can't write under $RUN_UNDER.
    image=build/cargo/reused-image
    echo "Reusing the verified image $image_key"
    return 0
  fi
  hash=$(sha256sum < bootstrap/image/antt.profdata.gz)
  # Cargo doesn't know of the profile, so another one needs a fresh build.
  [ "$(cat $profiled/hash 2> /dev/null)" = "$hash" ] || rm -rf $profiled
  mkdir -p $profiled
  echo "$hash" > $profiled/hash
  gzip -dc bootstrap/image/antt.profdata.gz > $profiled/antt.profdata

  lay_out_image
  cp build/stage2/{antt.shims,rattle.imports} "$workspace"
  cargo_in_workspace $workspace $profiled IMAGE_PROFILE="$PWD/$profiled/antt.profdata" -- \
    --offline --bin image -- -Lnative=. -Clink-arg=--build-id=sha1
}

# cargo_in_workspace WORKSPACE TARGET_DIR [VARIABLE=VALUE]... -- ARGUMENT... The last ones are for `cargo rustc`.
cargo_in_workspace() {
  local folder=$1 target_dir=$2 variables=()
  shift 2
  case "$target_dir" in
    /*) ;;
    *) target_dir=$PWD/$target_dir ;;
  esac
  while [ "$1" != -- ]; do
    variables+=("$1")
    shift
  done
  shift
  env -i -C ../antt LC_ALL=C PATH="$PATH" HOME="$HOME" ${CARGO_HOME:+"CARGO_HOME=$CARGO_HOME"} ${RUSTUP_HOME:+"RUSTUP_HOME=$RUSTUP_HOME"} \
    RUSTFLAGS="$RUSTFLAGS" RUSTC_WRAPPER="$RUSTC_WRAPPER" "${variables[@]}" \
    cargo rustc --release --target $musl --target-dir "$target_dir" --manifest-path "$PWD/$folder/Cargo.toml" "$@"
  require_same_crates "$folder/Cargo.lock"
}

# link COMPILER FOLDER NAME OPTION..
link() {
  step "$1" "$2" "$3" link --unproved "${@:4}" "$2"/*.object
  require_plain_files "$2/$3.link"
  mv --no-target-directory "$2/$3.link" "$2/$3"
  chmod +x "$2/$3"
}
