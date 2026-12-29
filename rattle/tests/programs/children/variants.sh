# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# The cases of variants.sh for a program that starts processes.

check_children() {
    fails children 'an executable that starts processes' '`std::os::linux::spawn_child` starts a process or controls one' 'needs `--mir`'

    verdict_options=(--mir)
    proves children 'its MIR, for another backend'
    if ! grep -qF 'this program may start processes' "$work/errors"; then
        echo '--mir did not say that the program may start processes'
        return 1
    fi
    if [[ $(head -c 4 "$out/children.verdict" | tr -d '\0') == $'\x7fELF' ]]; then
        echo '--mir wrote an executable'
        return 1
    fi

    edit children/src/main.rt 'use std::process::{' 'use std::os::linux::kill_child; use std::process::{'
    fails children 'signalling the process of any descriptor' 'nothing named `kill_child` is in scope'
    verdict_options=()
}
