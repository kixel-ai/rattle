# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# What the scripts here share. Each sources it, with a scratch folder and each library's name and folder as arguments.
set -euo pipefail

work=$1
shift
libraries=()
while (($#)); do
  libraries+=(--logic "$1=$2")
  shift 2
done
logic=(--logic-hashes "$LOGIC_HASHES" "${libraries[@]}")
mkdir -p "$work"

# Sets `options` to what this step takes of the options that every step here is given, for these library crates.
choose_options() {
  options=()
  case $1 in export | interpret) ;; *) options+=(--threads 8) ;; esac
  case $1 in logic | link | imports | export | interpret) ;; *) options+=(--library-crates "$2") ;; esac
}

# Prints the option that leaves out the hashes of the sources, for a step that records them.
unhashed() {
  case $1 in contracts | theorem) echo --no-source-hashes ;; esac
}

# step STEP CRATE ARGUMENT..., where $library names the crates that count as the library's.
step() {
  local options
  choose_options "$1" "$library"
  "$RATTLE" "$1" --crate-name "$2" "${options[@]}" --output "$work/$2.$1" "${@:3}"
}

# fails COMMAND...: it has to exit with 1, and not for a fault of the compiler's. Its errors go to $work/errors.
fails() {
  local status=0
  "$@" 2> "$work/errors" || status=$?
  [ $status = 1 ] && ! grep -q "compiler bug." "$work/errors"
}
