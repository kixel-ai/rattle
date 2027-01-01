#!/bin/bash
# run.sh RESERVED STALLED RACING: they write to their working directory.
set -euo pipefail

programs=($(realpath "$@"))
cd "$TEST_TMPDIR"

"${programs[0]}" <&- >&- 2>&-
[ "$(< other)" = kept ]
"${programs[0]}" < /dev/null >&- 2> errors
[ "$(< other) $(< errors)" = "kept another" ]
"${programs[0]}" < /dev/null > output 2>&-
[ "$(< other) $(< output)" = "kept a print" ]

# We hold both ends of the pipe, so it fills up and never breaks.
mkfifo pipe
exec 3<> pipe
timeout 30 "${programs[1]}" >&3
exec 3>&-
exec 3<> pipe
timeout 30 "${programs[1]}" exit >&3
exec 3>&-

for _ in {1..100}; do
  for how in "" exit; do
    "${programs[2]}" $how > output 2> count
    [ "$(stat -c %s output)" -ge "$(< count)" ]
  done
done
