#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# export-compiler-mir.sh OUTPUT [RATTLE]: writes the MIR of the whole compiler, and the shims between it and antt.
#
# RATTLE is a compiler that can build this source, by default $RATTLE_BIN or else build/rattle. An `antt` of this
# source has to be on the path, or where bootstrap.sh leaves it. README.md says what is in the folder OUTPUT.

set -euo pipefail
shopt -s inherit_errexit

[ $# = 1 ] || [ $# = 2 ] || { echo "usage: $0 OUTPUT [RATTLE]" >&2; exit 2; }
output=$(realpath "$1") rattle=${2:-${RATTLE_BIN:-$(dirname "$0")/../build/rattle}}
rattle=$(realpath "$rattle")
cd "$(dirname "$0")/.."
source bootstrap/steps.sh

[ -x "$rattle" ] || { echo "error: there is no compiler $rattle" >&2; exit 1; }
command -v antt > /dev/null || { echo "error: antt isn't on the path; build it with Cargo in ../antt" >&2; exit 1; }
[ ! -e "$output" ] || { echo "error: $output already exists" >&2; exit 1; }

# The folder gets its name only once it is whole. A step that is still running may write to it until then.
mkdir -p "$(dirname "$output")"
work=$(mktemp -d "$output.XXXXXX")
trap 'wait; rm -rf "$work"' EXIT
chmod 755 "$work"

generate_sources
compile "$rattle" "$work" compiler/cli/rattle mir
source_step "$rattle" "$work" compiler/antt shims

for crate in $(crates compiler/cli/rattle); do
  require_plain_files "$work/$(name "$crate")".{mir,interface,codegen-interface}
  echo "$(name "$crate") $(root "$crate")" $(for it in $(dependencies "$crate"); do name "$it"; done)
done > "$work/crates"
require_plain_files "$work/antt.shims"
(cd "$work" && sha256sum -- *) > "$work.sums"
mv "$work.sums" "$work/SHA256SUMS"
mv --no-target-directory "$work" "$output"
echo "$output has the MIR of $(wc -l < "$output/crates") crates."
