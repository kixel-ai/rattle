#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Tiered fail-closed Rattle compiler provisioning and Bazel driver.
#
# Tiers (from $1 or $QUEST_TIER, default "pr"):
#   pr      - Fast PR check: reuse cached main compiler for library-only edits (0s rebuild),
#             build 1-stage rattle-dev for compiler/logic/AnTT edits, run 5-stage bootstrap
#             only for bootstrap/intrinsic edits, and prove affected Bazel targets.
#   gate    - Batched quest-land merge-queue gate, which proves nothing: reuse the published compiler for
#             library-only batches, build 1-stage rattle-dev for the others, then compile every crate
#             and run every test that needs no proof (--//bazel:prove=false).
#   nightly - What landed, in full: 5-stage stage4==stage5 O3 bootstrap, the full proof suite and
#             //compiler:runs. Only then does it publish the compiler to RATTLE_COMPILER_CACHE (when writable).
#             With RATTLE_ROLLING=1, for each push to main, it takes the published compiler and image where
#             their sources are the same.
set -euo pipefail
shopt -s inherit_errexit

repo_root=$(git rev-parse --show-toplevel)
cd "$repo_root"

tier=${1:-${QUEST_TIER:-pr}}
case "$tier" in
  pr|gate|nightly) ;;
  *) echo "error: unknown rattle-proofs tier '$tier' (expected pr, gate, or nightly)" >&2; exit 2 ;;
esac

# Resolve merge base and collect changed files (plus unstaged and untracked files).
diff_merge_base=""

# The gate's builds run this compiler thousands of times, so O3 is worth its longer build there. The gate and the
# rolling proofs may link the image that an earlier proof run built from the same sources.
dev_mode=baseline
bootstrap_flags=() dev_flags=()
if [[ "$tier" == gate ]]; then
  dev_mode=optimize
  dev_flags=(--optimize)
  if [[ -n "${RATTLE_COMPILER_CACHE:-}" ]]; then
    bootstrap_flags=(--reuse-image-cache)
    dev_flags+=(--reuse-image-cache)
  fi
fi
rolling=0
if [[ "$tier" == nightly && "${RATTLE_ROLLING:-0}" == 1 ]]; then
  [[ -n "${RATTLE_COMPILER_CACHE:-}" ]] || { echo "error: RATTLE_ROLLING needs RATTLE_COMPILER_CACHE" >&2; exit 2; }
  rolling=1
  bootstrap_flags=(--reuse-image-cache)
fi
resolve_merge_base() {
  local base_ref=${QUEST_BASE:-${QUEST_LAND_BASE:-}}
  if [[ -z "$base_ref" ]]; then
    if git rev-parse --verify --quiet origin/main >/dev/null; then
      base_ref=origin/main
    elif git rev-parse --verify --quiet main >/dev/null; then
      base_ref=main
    fi
  fi
  [[ -n "$base_ref" ]] || return 1
  diff_merge_base=$(git merge-base "$base_ref" HEAD 2>/dev/null) || return 1
  [[ "$diff_merge_base" =~ ^[[:xdigit:]]{40}$ ]]
}

collect_changed_files() {
  {
    git diff --no-renames --name-only "$diff_merge_base"
    git ls-files --others --exclude-standard
  } | LC_ALL=C sort -u
}

touched_bootstrap=0
touched_compiler_or_logic=0
touched_core_prover_or_logic=0
touched_image_files=0
touched_library=()
touched_compiler_pkgs=()
touched_tools=()
touched_tests=()
have_diff=0

if [[ "$tier" != nightly ]] && resolve_merge_base && changed_output=$(collect_changed_files); then
  have_diff=1
  mapfile -t changed_files <<< "$changed_output"
  for f in "${changed_files[@]}"; do
    [[ -n "$f" ]] || continue
    case "$f" in
      *.md) continue ;;
      x86-model/x86/lean/*|x86-model/x86-user/lean/*|x86-model/x86-run/*|x86-model/x86-demo/*|x86-model/x86-examples/*)
        continue
        ;;
    esac
    # Classify bootstrap/migration triggers independently so compiler/cli, lower, and
    # core/intrinsics edits still fall through below to populate touched_compiler_pkgs
    # and touched_library for PR-tier target selection.
    case "$f" in
      rattle/bootstrap.sh|rattle/bootstrap/*|rattle/reference/*|rattle/compiler/cli/*|rattle/compiler/lower/src/built_in.rt|rattle/compiler/lower/src/emitter*|rattle/library/core/src/intrinsics*|rattle/third_party/*/bootstrap/*|rattle/third_party/*/reference/*|rattle/third_party/*/compiler/cli/*)
        touched_bootstrap=1
        touched_compiler_or_logic=1
        touched_core_prover_or_logic=1
        touched_image_files=1
        ;;
    esac
    # Map rattle/third_party/<project>/<rest> -> rattle/<rest> for package selection while
    # still setting conservative compiler/image flags for third_party sources below.
    pkg_path=$f
    case "$f" in
      rattle/third_party/*/*/*)
        rest=${f#rattle/third_party/}
        pkg_path="rattle/${rest#*/}"
        touched_compiler_or_logic=1
        touched_core_prover_or_logic=1
        touched_image_files=1
        ;;
      rattle/third_party/*)
        touched_compiler_or_logic=1
        touched_core_prover_or_logic=1
        touched_image_files=1
        ;;
    esac
    case "$pkg_path" in
      rattle/bootstrap.sh|rattle/bootstrap/*|rattle/reference/*)
        ;;
      rattle/bootstrap-dev.sh)
        # Dev driver only; exercise 1-stage dev build without forcing 5-stage.
        touched_compiler_or_logic=1
        touched_core_prover_or_logic=1
        touched_image_files=1
        ;;
      antt/crates/*|antt/kernels/*|antt/Cargo.*|antt/rust-toolchain.toml|antt/lib/*|antt/port/*|antt/third_party/*|rattle/logic/*|rattle/bazel/*|rattle/MODULE.bazel|rattle/BUILD.bazel|x86-model/*)
        touched_compiler_or_logic=1
        touched_core_prover_or_logic=1
        touched_image_files=1
        ;;
      rattle/compiler/*)
        touched_compiler_or_logic=1
        case "$pkg_path" in
          rattle/compiler/antt-facade/*)
            touched_core_prover_or_logic=1
            touched_image_files=1
            ;;
          rattle/compiler/proving/*|rattle/compiler/backend/*|rattle/compiler/lower/*|rattle/compiler/typeck/*|rattle/compiler/borrowck/*|rattle/compiler/mir/*|rattle/compiler/types/*|rattle/compiler/traits/*|rattle/compiler/antt/*)
            touched_core_prover_or_logic=1
            ;;
        esac
        dir=$(dirname "${pkg_path#rattle/}")
        while [[ "$dir" != "." && "$dir" != "/" && ! -f "rattle/$dir/BUILD.bazel" ]]; do
          dir=$(dirname "$dir")
        done
        if [[ -f "rattle/$dir/BUILD.bazel" ]]; then
          touched_compiler_pkgs+=("//$dir")
        fi
        ;;
      rattle/library/third_party/*)
        # Library crates symlink into library/third_party/<project>/<crate>/...
        rest=${pkg_path#rattle/library/third_party/}
        rest=${rest#*/}
        crate=${rest%%/*}
        if [[ -n "$crate" && -f "rattle/library/$crate/BUILD.bazel" ]]; then
          touched_library+=("$crate")
        fi
        ;;
      rattle/library/*)
        rest=${pkg_path#rattle/library/}
        crate=${rest%%/*}
        if [[ -n "$crate" && -f "rattle/library/$crate/BUILD.bazel" ]]; then
          touched_library+=("$crate")
        fi
        case "$rest" in
          */tests/*)
            dir=$(dirname "${pkg_path#rattle/}")
            while [[ "$dir" != "." && "$dir" != "/" && ! -f "rattle/$dir/BUILD.bazel" ]]; do
              dir=$(dirname "$dir")
            done
            if [[ -f "rattle/$dir/BUILD.bazel" ]]; then
              touched_tests+=("//$dir")
            fi
            ;;
        esac
        ;;
      rattle/tools/*)
        rest=${pkg_path#rattle/tools/}
        tool=${rest%%/*}
        [[ -n "$tool" ]] && touched_tools+=("$tool")
        ;;
      rattle/tests/outside/*)
        # Separate Bazel module listed in rattle/REPO.bazel ignore_directories.
        ;;
      rattle/tests/*)
        dir=$(dirname "${pkg_path#rattle/}")
        while [[ "$dir" != "." && "$dir" != "/" && ! -f "rattle/$dir/BUILD.bazel" ]]; do
          dir=$(dirname "$dir")
        done
        if [[ -f "rattle/$dir/BUILD.bazel" ]]; then
          touched_tests+=("//$dir")
        fi
        ;;
      scripts/rattle-proofs.sh|scripts/build-jobs.sh)
        touched_core_prover_or_logic=1
        ;;
    esac
  done
else
  if [[ "$tier" != nightly && -n "${QUEST_LAND_BASE:-}" ]]; then
    echo "error: QUEST_LAND_BASE ($QUEST_LAND_BASE) is set but merge base could not be resolved; refusing to guess candidate diff or seed" >&2
    exit 1
  fi
  # Nightly or missing local base ref: fail closed by treating everything as touched.
  touched_bootstrap=1
  touched_compiler_or_logic=1
  touched_core_prover_or_logic=1
  touched_image_files=1
fi

# Compute memory-bounded Bazel --local_ram_resources from active cgroup + host RAM.
bazel_local_ram_mb() {
  local host_mb cgroup_mb
  read -r host_mb cgroup_mb < <("$repo_root/scripts/memory-limit.sh")

  local budget_mb=0
  if (( cgroup_mb > 0 )); then
    budget_mb=$(( (cgroup_mb > 4096 ? cgroup_mb - 4096 : cgroup_mb) * 80 / 100 ))
  fi
  if (( host_mb > 0 )); then
    # Cap at 50% of host RAM so concurrent jobs share large hosts cleanly.
    local host_share=$(( host_mb * 50 / 100 ))
    if (( budget_mb == 0 || host_share < budget_mb )); then
      budget_mb=$host_share
    fi
  fi
  if (( budget_mb < 8192 )); then
    budget_mb=8192
  fi
  printf '%s\n' "$budget_mb"
}

mkdir -p rattle/build
work=$(mktemp -d)
rust_tests=""
trap '[[ -z "$rust_tests" ]] || kill "$rust_tests" 2>/dev/null || true; rm -rf "$work"' EXIT
export QUEST_GATE_WORK="$work" QUEST_DEV_MODE="$dev_mode"
export CARGO_BUILD_JOBS
CARGO_BUILD_JOBS=$("$repo_root/scripts/build-jobs.sh" 6)

# Compute expected source stamps and cache keys under lock using build_antt_dev + generate_sources
# so library-only PRs and warm dev worktrees avoid recompiling AnTT or Print.antt.
compute_expected_stamps() {
  flock rattle/build/quest-logic-hashes.lock bash -euo pipefail -c '
    shopt -s inherit_errexit
    cd rattle
    source bootstrap/steps.sh
    build_antt_dev
    export PATH="$PWD/build/cargo/release:$PATH"
    generate_sources
    antt_bin=$PWD/build/cargo/release/antt
    expected_antt=$("$antt_bin" --version | sed -n '\''s/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p'\'')
    [ -n "$expected_antt" ] || { echo "error: missing AnTT source hash" >&2; exit 1; }
    printf "%s\n" "$expected_antt" > "$QUEST_GATE_WORK/expected-antt"
    compiler_version > "$QUEST_GATE_WORK/expected-version"
    expected_compiler=$(cut -d" " -f1 "$QUEST_GATE_WORK/expected-version")
    hash_compiler_only > "$QUEST_GATE_WORK/expected-compiler-only"
    hash_logic > "$QUEST_GATE_WORK/expected-logic"
    LC_ALL=C sort -u "$QUEST_GATE_WORK/expected-logic" -o "$QUEST_GATE_WORK/expected-logic"
    expected_logic_sha256=$(sha256sum "$QUEST_GATE_WORK/expected-logic" | cut -d" " -f1)
    expected_image_sha256=$(hash_image)
    printf "%s\n" "$expected_image_sha256" > "$QUEST_GATE_WORK/expected-image"
    hash_dev_image "$QUEST_DEV_MODE" > "$QUEST_GATE_WORK/expected-dev-image"
    printf "%s-%s-%s-%s\n" "$expected_antt" "$expected_compiler" "$expected_logic_sha256" "$expected_image_sha256" > "$QUEST_GATE_WORK/full-key"
    printf "%s-%s-%s-%s\n" "$expected_antt" "$(cat "$QUEST_GATE_WORK/expected-compiler-only")" "$expected_logic_sha256" "$expected_image_sha256" > "$QUEST_GATE_WORK/compiler-only-key"
  '
}

run_steps_helper() {
  bash -euo pipefail -c 'shopt -s inherit_errexit; cd rattle; source bootstrap/steps.sh; "$@"' _ "$@"
}

# Bounded pruning for opt-in Bazel --disk_cache and RATTLE_DEV_CACHE so --batch runs (which
# never leave an idle Bazel server for Bazel's own GC) cannot grow caches past their cap.
prune_bazel_disk_cache() {
  local dir=$1 max_gib=${2:-150}
  [[ -d "$dir" && -w "$dir" ]] || return 0
  local lock="$dir/.rattle-prune.lock" stamp="$dir/.rattle-prune.stamp"
  (
    exec 9>"$lock" 2>/dev/null || exit 0
    flock -n 9 || exit 0
    local now mtime=0
    now=$(date +%s)
    [[ -f "$stamp" ]] && mtime=$(stat -c %Y "$stamp" 2>/dev/null || echo 0)
    (( now - mtime >= 1800 )) || exit 0
    touch "$stamp"
    local max_kb=$(( max_gib * 1048576 )) low_kb=$(( max_gib * 786432 )) used_kb
    used_kb=$(du -sk "$dir" 2>/dev/null | awk '{print $1}')
    [[ "$used_kb" =~ ^[0-9]+$ && "$used_kb" -gt "$max_kb" ]] || exit 0
    local target_reclaim=$(( (used_kb - low_kb) * 1024 )) reclaimed=0
    while IFS=$'\t' read -r _ bytes path; do
      [[ -f "$path" && ! -L "$path" ]] || continue
      rm -f -- "$path" 2>/dev/null || continue
      reclaimed=$(( reclaimed + bytes ))
      (( reclaimed >= target_reclaim )) && break
    done < <(find "$dir/cas" "$dir/ac" -type f -printf '%T@\t%s\t%p\n' 2>/dev/null | sort -n)
  ) || true
}

prune_dev_cache() {
  local dir=$1 max_gib=${2:-24}
  [[ -d "$dir" && -w "$dir" ]] || return 0
  local lock="$dir/.rattle-prune.lock" stamp="$dir/.rattle-prune.stamp"
  (
    exec 9>"$lock" 2>/dev/null || exit 0
    flock -n 9 || exit 0
    local now mtime=0
    now=$(date +%s)
    [[ -f "$stamp" ]] && mtime=$(stat -c %Y "$stamp" 2>/dev/null || echo 0)
    (( now - mtime >= 1800 )) || exit 0
    touch "$stamp"
    local max_kb=$(( max_gib * 1048576 )) low_kb=$(( max_gib * 786432 )) used_kb
    used_kb=$(du -sk "$dir" 2>/dev/null | awk '{print $1}')
    [[ "$used_kb" =~ ^[0-9]+$ && "$used_kb" -gt "$max_kb" ]] || exit 0
    local target_reclaim=$(( used_kb - low_kb )) reclaimed=0
    while IFS=$'\t' read -r _ entry; do
      [[ -d "$entry" && ! -L "$entry" ]] || continue
      local ekb
      ekb=$(du -sk "$entry" 2>/dev/null | awk '{print $1}')
      rm -rf -- "$entry" 2>/dev/null || continue
      [[ "$ekb" =~ ^[0-9]+$ ]] && reclaimed=$(( reclaimed + ekb ))
      (( reclaimed >= target_reclaim )) && break
    done < <(find "$dir" -mindepth 2 -maxdepth 2 -type d ! -name '.*' -printf '%T@\t%p\n' 2>/dev/null | sort -n)
  ) || true
}

cache_root=""
if [[ -n "${RATTLE_COMPILER_CACHE:-}" ]]; then
  cache_root=$(realpath -m "$RATTLE_COMPILER_CACHE")
fi
if [[ -n "${RATTLE_DEV_CACHE:-}" ]]; then
  prune_dev_cache "$(realpath -m "$RATTLE_DEV_CACHE")" "${RATTLE_DEV_CACHE_MAX_GIB:-24}"
fi

compute_expected_stamps
expected_antt=$(cat "$work/expected-antt")
expected_image=$(cat "$work/expected-image")
expected_dev_image=$(cat "$work/expected-dev-image")
full_key=$(cat "$work/full-key")
compiler_only_key=$(cat "$work/compiler-only-key")

can_reuse_local_rattle() {
  [[ -x rattle/build/rattle ]] || return 1
  if [[ -f rattle/build/rattle.image-hash ]]; then
    [[ "$(cat rattle/build/rattle.image-hash)" == "$expected_image" ]] || return 1
  elif [[ "$touched_image_files" -eq 1 ]]; then
    return 1
  fi
  run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version" 2>/dev/null
}

can_reuse_local_rattle_dev() {
  [[ -x rattle/build/rattle-dev && -f rattle/build/rattle-dev.image-hash ]] || return 1
  [[ "$(cat rattle/build/rattle-dev.image-hash)" == "$expected_dev_image" ]] || return 1
  run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle-dev" "$expected_antt" "$work/expected-version" 2>/dev/null
}

record_rattle_image_hash() {
  local tmp
  tmp=$(mktemp rattle/build/.image-hash.XXXXXX)
  printf '%s\n' "$expected_image" > "$tmp"
  mv -T "$tmp" rattle/build/rattle.image-hash
}

# Resolve the latest verified compiler matching compiler_only_key. Prefer the atomic `.key`
# pointer updated after nightly finishes uploading Bazel remote cache entries so library-only
# queue batches use the exact compiler digest that populated the remote cache.
resolve_by_compiler_entry() {
  [[ -n "$cache_root" ]] || return 1
  local key_file="$cache_root/by-compiler/$compiler_only_key.key" target_key
  if [[ -f "$key_file" && ! -L "$key_file" ]]; then
    target_key=$(head -n 1 "$key_file" | tr -d '\r\n')
    if [[ -n "$target_key" && "$target_key" != */* && "$target_key" != .* ]] && \
       run_steps_helper verify_cached_rattle "$cache_root/$target_key"; then
      printf '%s\n' "$cache_root/$target_key"
      return 0
    fi
  fi
  if run_steps_helper verify_cached_rattle "$cache_root/by-compiler/$compiler_only_key"; then
    printf '%s\n' "$cache_root/by-compiler/$compiler_only_key"
    return 0
  fi
  return 1
}

# Build Bazel invocation flags.
bazel_startup_flags=()
if [[ -n "${RATTLE_BAZEL_OUTPUT_BASE:-}" ]]; then
  output_base=$(realpath -m "$RATTLE_BAZEL_OUTPUT_BASE")
  mkdir -p "$output_base"
  bazel_startup_flags+=("--output_base=$output_base")
fi

ram_mb=$(bazel_local_ram_mb)
bazel_flags=("--//bazel:antt=//:built_antt" "--local_resources=memory=$ram_mb")
if [[ -n "${RATTLE_BAZEL_DISK_CACHE:-}" ]]; then
  disk_cache=$(realpath -m "$RATTLE_BAZEL_DISK_CACHE")
  mkdir -p "$disk_cache" 2>/dev/null || true
  if [[ -d "$disk_cache" ]]; then
    bazel_flags+=("--disk_cache=$disk_cache")
    if [[ -w "$disk_cache" ]]; then
      max_size=${RATTLE_BAZEL_DISK_CACHE_MAX_SIZE:-150G}
      bazel_flags+=("--experimental_disk_cache_gc_max_size=$max_size" "--experimental_disk_cache_gc_idle_delay=10s")
      max_gib=${max_size%[Gg]*}
      [[ "$max_gib" =~ ^[0-9]+$ ]] || max_gib=150
      prune_bazel_disk_cache "$disk_cache" "$max_gib"
    fi
  fi
fi
if [[ -n "${RATTLE_BAZEL_REMOTE_CACHE:-}" ]]; then
  bazel_flags+=(
    "--remote_cache=$RATTLE_BAZEL_REMOTE_CACHE"
    "--remote_timeout=${RATTLE_BAZEL_REMOTE_TIMEOUT:-30s}"
  )
  if [[ "${RATTLE_BAZEL_REMOTE_UPLOAD:-0}" != "1" ]]; then
    bazel_flags+=("--remote_upload_local_results=false")
  fi
fi

# The facade's Rust tests need AnTT but no Rattle compiler. AnTT's largest crate takes minutes to compile on one core, so
# after a change to it the gate starts on them while it builds the compiler, and not once all else has finished.
start_rust_tests() {
  [[ "$tier" == gate && -z "$rust_tests" ]] || return 0
  (cd "$repo_root/rattle" && exec bazel "${bazel_startup_flags[@]}" build --noshow_progress "${bazel_flags[@]}" \
    --build_tests_only //compiler/antt-facade:all) > "$work/rust-tests.log" 2>&1 &
  rust_tests=$!
}

# Builds rattle-dev in one stage. Only proved compilers are published, so a landing batch may lie several landed
# changes past the newest. That one usually builds the batch as well. If it can't, the batches before may have taught
# the compiler something and then called it, so the merge base's own compiler is built first.
build_rattle_dev() {
  local seed=() nearest
  start_rust_tests
  if [[ -n "$cache_root" && -n "${QUEST_LAND_BASE:-}" ]]; then
    if ! run_steps_helper find_verified_seed_in_cache "$cache_root" "$diff_merge_base" 1 > /dev/null &&
       nearest=$(run_steps_helper nearest_cached_seed "$cache_root" "$diff_merge_base"); then
      echo "note: the newest proved compiler at or below the merge base is that of ${nearest%% *}"
      "$repo_root/rattle/bootstrap-dev.sh" "${dev_flags[@]}" "${nearest#* }" && return 0
      echo "note: that compiler can't build this batch, so the merge base's own is built first" >&2
    fi
    seed[0]=$(run_steps_helper seed_for_commit "$cache_root" "$diff_merge_base" "$work/seed" any "${bootstrap_flags[@]}") || return 1
  elif [[ -n "$cache_root" ]]; then
    seed[0]=$(run_steps_helper find_verified_seed_in_cache "$cache_root" "$diff_merge_base" 0) || seed=()
  fi
  "$repo_root/rattle/bootstrap-dev.sh" "${dev_flags[@]}" "${seed[@]}"
}

# Provision the compiler binary according to tier and touched areas.
rattle_bazel_flags=()
compiler_mode=""

if [[ "$rolling" -eq 1 ]] && by_compiler_entry=$(resolve_by_compiler_entry); then
  # No source of the compiler changed since a proof run published this one, which passed stage4 == stage5.
  rm -f rattle/build/rattle.image-hash
  run_steps_helper install_atomic "$by_compiler_entry/rattle" "$repo_root/rattle/build/rattle"
  run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version" library-only
  record_rattle_image_hash
  rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped" "--//bazel:allow_stale_rattle=true")
  compiler_mode="bootstrapped (published; its sources are unchanged)"

elif [[ "$tier" == nightly || ( "$tier" == pr && "$touched_bootstrap" -eq 1 ) ]]; then
  # Bootstrap/reference/CLI/intrinsic PRs and nightly runs ALWAYS perform a real seeded
  # 5-stage bootstrap (stage4 == stage5) from a pre-change seed rather than reusing any
  # target-tree cache hit (which would skip migration checks and reference-source changes).
  seed=""
  if [[ -n "$cache_root" && "$tier" == nightly ]]; then
    # A push cancels the cache refresh of the one before, so the parent's compiler may be missing.
    parent=$(git rev-parse --verify --quiet "HEAD^" || true)
    seed=$(run_steps_helper seed_for_commit "$cache_root" "$parent" "$work/seed" any) || seed=""
  elif [[ -n "$cache_root" && -n "${QUEST_LAND_BASE:-}" ]]; then
    # The merge base may have changed the compiler, and nightly.yml takes most of an hour to publish it.
    seed=$(run_steps_helper seed_for_commit "$cache_root" "$diff_merge_base" "$work/seed" "${bootstrap_flags[@]}")
  elif [[ -n "${QUEST_LAND_BASE:-}" ]]; then
    :
  elif [[ -n "$cache_root" && -n "$diff_merge_base" ]] && seed=$(run_steps_helper find_verified_seed_in_cache "$cache_root" "$diff_merge_base" 1); then
    :
  elif [[ -n "$cache_root" ]] && seed=$(run_steps_helper find_verified_seed_in_cache "$cache_root" "$diff_merge_base" 0); then
    echo "warning: merge-base seed unavailable locally; using latest verified cached seed $seed (queue gate enforces exact merge-base seed)" >&2
  elif [[ -x rattle/build/rattle ]]; then
    seed="$repo_root/rattle/build/rattle"
    [[ "$tier" == nightly ]] || echo "warning: using local rattle/build/rattle as seed (may already be a post-change build; queue gate enforces exact merge-base seed)" >&2
  fi
  if [[ -z "$seed" ]]; then
    echo "error: 5-stage bootstrap required ($tier, touched_bootstrap=$touched_bootstrap) but no verified pre-change seed found (cache=${cache_root:-<unset>}, merge_base=${diff_merge_base:-<none>})" >&2
    exit 1
  fi
  echo "Running 5-stage bootstrap (stage4==stage5) from verified seed: $seed"
  rm -f rattle/build/rattle.image-hash rattle/build/publish-later
  RATTLE_PUBLISH_LATER=$([[ "$tier" != nightly ]] || echo "$repo_root/rattle/build/publish-later") \
    "$repo_root/rattle/bootstrap.sh" "${bootstrap_flags[@]}" "$seed"
  run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version"
  if [[ -n "$cache_root" ]]; then
    antt_key=$(run_steps_helper hash_antt_dev_inputs)
    if run_steps_helper verify_cached_file "$cache_root/antt-dev/$antt_key" antt; then
      run_steps_helper sync_file "$cache_root/antt-dev/$antt_key/antt" "$repo_root/rattle/build/cargo/release/antt" 755
    fi
  fi
  compiler_mode="bootstrapped (5-stage verified)"
  rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped")

elif [[ "$touched_compiler_or_logic" -eq 0 ]]; then
  # Pure library / tools / tests change: never run a 5-stage rebuild; reuse verified compiler matching compiler-only + logic + AnTT.
  if can_reuse_local_rattle; then
    rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped")
    compiler_mode="bootstrapped (local exact)"
  elif [[ -n "$cache_root" ]] && run_steps_helper verify_cached_rattle "$cache_root/$full_key"; then
    rm -f rattle/build/rattle.image-hash
    run_steps_helper install_atomic "$cache_root/$full_key/rattle" "$repo_root/rattle/build/rattle"
    run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version"
    record_rattle_image_hash
    rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped")
    compiler_mode="bootstrapped (RATTLE_COMPILER_CACHE exact)"
  elif by_compiler_entry=$(resolve_by_compiler_entry); then
    # Verify local build/rattle SHA before skipping copy; atomically replace stale worktree binary.
    want_sha=$(cat "$by_compiler_entry/rattle.sha256")
    have_sha=""
    [[ -x rattle/build/rattle ]] && have_sha=$(sha256sum rattle/build/rattle | cut -d' ' -f1)
    if [[ "$have_sha" != "$want_sha" ]]; then
      rm -f rattle/build/rattle.image-hash
      run_steps_helper install_atomic "$by_compiler_entry/rattle" "$repo_root/rattle/build/rattle"
    fi
    run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version" library-only
    record_rattle_image_hash
    # The library is part of the compiler's own hash, so //:bootstrapped would refuse this one. Its AnTT and
    # logic were just compared, and the key that found it covers the compiler's other sources.
    rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped" "--//bazel:allow_stale_rattle=true")
    compiler_mode="bootstrapped (RATTLE_COMPILER_CACHE compiler-only reuse; library-only diff)"
  elif can_reuse_local_rattle_dev; then
    rattle_bazel_flags=("--//bazel:rattle=//:development")
    compiler_mode="development (local exact rattle-dev, $dev_mode)"
  else
    echo "note: no matching cached compiler in RATTLE_COMPILER_CACHE; building 1-stage rattle-dev" >&2
    build_rattle_dev
    run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle-dev" "$expected_antt" "$work/expected-version"
    rattle_bazel_flags=("--//bazel:rattle=//:development")
    compiler_mode="development (1-stage rattle-dev, $dev_mode)"
  fi

else
  # Compiler / logic / AnTT change in pr or gate tier: reuse exact 5-stage or local rattle-dev hit
  # if present, otherwise build fast 1-stage rattle-dev (single-target incremental Cargo + RATTLE_DEV_CACHE).
  if can_reuse_local_rattle; then
    rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped")
    compiler_mode="bootstrapped (local exact)"
  elif [[ -n "$cache_root" ]] && run_steps_helper verify_cached_rattle "$cache_root/$full_key"; then
    rm -f rattle/build/rattle.image-hash
    run_steps_helper install_atomic "$cache_root/$full_key/rattle" "$repo_root/rattle/build/rattle"
    run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle" "$expected_antt" "$work/expected-version"
    record_rattle_image_hash
    rattle_bazel_flags=("--//bazel:rattle=//:bootstrapped")
    compiler_mode="bootstrapped (RATTLE_COMPILER_CACHE exact)"
  elif can_reuse_local_rattle_dev; then
    rattle_bazel_flags=("--//bazel:rattle=//:development")
    compiler_mode="development (local exact rattle-dev, $dev_mode)"
  else
    build_rattle_dev
    run_steps_helper check_rattle_stamps "$repo_root/rattle/build/rattle-dev" "$expected_antt" "$work/expected-version"
    rattle_bazel_flags=("--//bazel:rattle=//:development")
    compiler_mode="development (1-stage rattle-dev, $dev_mode)"
  fi
fi

# Prints the tests that //... leaves out with --//bazel:prove=false.
tests_that_need_proofs() {
  (
    cd rattle
    # cquery analyzes all that its expression names, and some manual targets are there to fail.
    {
      echo 'set('
      bazel "${bazel_startup_flags[@]}" query --noshow_progress 'kind(".*_test rule", //...) except attr(tags, "\bmanual\b", //...)'
      echo ')'
    } > "$work/tests"
    bazel "${bazel_startup_flags[@]}" cquery --noshow_progress "${rattle_bazel_flags[@]}" --//bazel:prove=false --query_file="$work/tests" --output=starlark \
      --starlark:expr='target.label if "IncompatiblePlatformProvider" in providers(target) else ""' | sed -n 's/^@@//p'
  )
}

# Select Bazel targets by tier.
targets=()
full_gate_targets=(
  //library/core //library/os //library/access //library/heap //library/global //library/alloc //library/std
  //library/arena //library/bump
  //compiler:proved //compiler:verdicts
  //compiler/cli/tests/recursion/... //tools/stack-depth/tests/... //tools/format/cli:cli_test
)

if [[ "$tier" == gate ]]; then
  # Every crate's code, and every test but those whose rules say NEEDS_PROOF. nightly.yml proves the batch once it has
  # landed.
  bazel_flags+=("--//bazel:prove=false" "--build_tests_only=false")
  targets=(//... //compiler:runs)
elif [[ "$tier" == nightly ]]; then
  targets=("${full_gate_targets[@]}" //compiler:runs)
  # And each test that the gate skips, for its own or a dependency's NEEDS_PROOF.
  skipped=$(tests_that_need_proofs)
  [[ -n "$skipped" ]] || { echo "error: found none of the tests that the gate skips" >&2; exit 1; }
  mapfile -t -O "${#targets[@]}" targets <<< "$skipped"
  # The gate ran the tests that landed since the last proof run, but proved none of their programs.
  if proved=$(git merge-base origin/proved HEAD 2>/dev/null); then
    while IFS= read -r file; do
      dir=$(dirname "${file#rattle/}")
      while [[ "$dir" != . && ! -f "rattle/$dir/BUILD.bazel" ]]; do dir=$(dirname "$dir"); done
      [[ "$dir" == . ]] || targets+=("//$dir/...")
    done < <(git diff --no-renames --name-only "$proved" HEAD -- rattle/tests 'rattle/library/*/tests' ':!rattle/tests/outside' ':!*.md')
    mapfile -t targets < <(printf '%s\n' "${targets[@]}" | LC_ALL=C sort -u)
  fi
elif [[ "$have_diff" -eq 0 ]]; then
  # Missing base ref in pr tier: fail closed by proving the full gate target set.
  targets=("${full_gate_targets[@]}")
else
  # PR tier: prove affected targets only. nightly.yml proves the full suite after landing.
  declare -A seen_target=()
  add_target() {
    local t
    for t in "$@"; do
      [[ -n "$t" && -z "${seen_target[$t]:-}" ]] || continue
      seen_target[$t]=1
      targets+=("$t")
    done
  }

  # 1. Downstream closure of touched library crates.
  for crate in "${touched_library[@]}"; do
    case "$crate" in
      core) add_target //library/core //library/os //library/access //library/global //library/heap //library/alloc //library/std //library/arena //library/bump ;;
      os) add_target //library/os //library/access //library/heap //library/std ;;
      access) add_target //library/access //library/heap //library/std ;;
      global) add_target //library/global //library/alloc //library/std ;;
      heap) add_target //library/heap //library/std ;;
      alloc) add_target //library/alloc //library/std ;;
      std) add_target //library/std ;;
      *) add_target "//library/$crate:all" ;;
    esac
  done

  # 2. Core prover/logic/AnTT/Bazel/bootstrap sanity proof.
  if [[ "$touched_core_prover_or_logic" -eq 1 ]]; then
    add_target //library/core
  fi

  # 3. Touched compiler packages: explicitly query manual *_test targets so bazel test runs them.
  # Exclude the two cases_test targets tracked as pre-existing main failures in
  # quest/m1/crate-loader-cfg-erasure-and-cases-gate.md until that quest lands.
  if (( ${#touched_compiler_pkgs[@]} > 0 )); then
    mapfile -t unique_pkgs < <(printf '%s\n' "${touched_compiler_pkgs[@]}" | LC_ALL=C sort -u)
    expr=""
    for pkg in "${unique_pkgs[@]}"; do
      expr="${expr:+$expr + }$pkg/..."
    done
    queried_output=$(cd "$repo_root/rattle" && bazel "${bazel_startup_flags[@]}" query "kind('.*_test', $expr) except set(//compiler/typeck/tests:cases_test //compiler/elaborate/tests:cases_test)")
    if [[ -n "$queried_output" ]]; then
      mapfile -t queried <<< "$queried_output"
      add_target "${queried[@]}"
    fi
  fi

  # 4. Touched tools.
  for tool in "${touched_tools[@]}"; do
    case "$tool" in
      format) add_target //tools/format/cli:cli_test //tools/format:format_test //tools/format/tests:format_tests_test ;;
      stack-depth) add_target //tools/stack-depth/tests/... //tools/stack-depth:stack_depth_verdict_test ;;
      tracer) add_target //tools/tracer/trace:trace_test //tools/tracer:tracer_verdict_test ;;
    esac
  done

  # 5. Touched test packages.
  if (( ${#touched_tests[@]} > 0 )); then
    mapfile -t unique_tests < <(printf '%s\n' "${touched_tests[@]}" | LC_ALL=C sort -u)
    for tpkg in "${unique_tests[@]}"; do
      add_target "$tpkg/..."
    done
  fi

  # Safety net if a matching path yielded no explicit target.
  if (( ${#targets[@]} == 0 )); then
    add_target //library/core //tools/format/cli:cli_test
  fi
fi

bazel_flags+=("${rattle_bazel_flags[@]}")
if [[ -n "$rust_tests" ]]; then
  wait "$rust_tests" || { cat "$work/rust-tests.log" >&2; exit 1; }
  rust_tests=""
fi

echo "rattle-proofs: tier=$tier compiler=$compiler_mode ram=${ram_mb}MB targets=${#targets[@]}"
printf '  %s\n' "${targets[@]}"

if [[ "$tier" == nightly ]]; then
  rm -rf "$work"
  (cd "$repo_root/rattle" && bazel "${bazel_startup_flags[@]}" test "${bazel_flags[@]}" "${targets[@]}")
  # Queue batches and PRs start from a published compiler, so it has to be one whose proofs passed.
  if [[ -f rattle/build/publish-later ]]; then
    mapfile -t publish < rattle/build/publish-later
    run_steps_helper publish_compiler_cache "$cache_root" build/rattle "${publish[@]}"
    rm rattle/build/publish-later
  fi
  if [[ -n "$cache_root" && -d "$cache_root" && -w "$cache_root" ]] && \
     run_steps_helper verify_cached_rattle "$cache_root/$full_key"; then
    mkdir -p "$cache_root/by-compiler"
    tmp_key=$(mktemp "$cache_root/by-compiler/.key.XXXXXX")
    printf '%s\n' "$full_key" > "$tmp_key"
    mv -T "$tmp_key" "$cache_root/by-compiler/$compiler_only_key.key"
  fi
  exit 0
fi

cd "$repo_root/rattle"
if [[ "$tier" == gate ]]; then
  rm -rf "$work"
  exec bazel "${bazel_startup_flags[@]}" test "${bazel_flags[@]}" "${targets[@]}"
fi

query_expr=""
for t in "${targets[@]}"; do
  query_expr="${query_expr:+$query_expr + }$t"
done
test_targets=$(bazel "${bazel_startup_flags[@]}" query "kind('.*_test|test_suite', $query_expr)")
rm -rf "$work"
if [[ -n "$test_targets" ]]; then
  exec bazel "${bazel_startup_flags[@]}" test "${bazel_flags[@]}" "${targets[@]}"
else
  exec bazel "${bazel_startup_flags[@]}" build "${bazel_flags[@]}" "${targets[@]}"
fi
