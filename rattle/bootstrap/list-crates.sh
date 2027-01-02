#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# list-crates.sh [LABEL]...: prints a line of crates.sh, from Bazel, for each of these crates and those below them.
# With no label it prints all of crates.sh. After a change to the bootstrap's graph:
#
#   crates=$(bootstrap/list-crates.sh) && echo "$crates" > bootstrap/crates.sh
set -euo pipefail
cd "$(dirname "$0")/.."

if [ $# = 0 ]; then
  sed '/^crate /,$d' bootstrap/crates.sh
  set -- compiler/cli/rattle compiler/cli/bootstrap compiler/cli/listing compiler/cli/verified
fi

rules=$(mktemp)
trap 'rm -f "$rules"' EXIT
bazel query --noshow_progress --noimplicit_deps --output=xml \
  "kind('_(library|binary|conditional_binary|hosted_binary) rule', deps(set(${*/#///})))" > "$rules"
python3 - "$rules" "$@" <<'PY'
import sys
import xml.etree.ElementTree as ET


def short(label):
    """A label as the scripts write it: with no slashes, and no name if that is its folder's."""
    folder, _, name = label.removeprefix("//").partition(":")
    return folder if name in ("", folder.rpartition("/")[2]) else f"{folder}:{name}"


def quoted(word):
    if "'" in word:
        raise SystemExit(f"error: {word} has a quote")
    return f"'{word}'"


def options(rule, name):
    """As in crate_words of bazel/proofs.bzl."""
    lists = {it.get("name"): [value.get("value") for value in it] for it in rule.findall("list")}
    text = {it.get("name"): it.get("value") for it in rule if it.tag in ("string", "boolean")}
    pairs = [(it[0].get("value"), it[1].get("value")) for it in rule.findall("dict[@name='crate_env']/pair")]
    words = [word for it in lists.get("crate_features", []) for word in ("--feature", f"{name}/{it}")]
    if text.get("debug_assertions") == "false":
        words += ["--no-debug-assertions", name]
    if text.get("crate_edition"):
        words += ["--edition", f"{name}/{text['crate_edition']}"]
    return words + [word for key, value in pairs for word in ("--env", f"{name}/{key}={value}")]


def root_of(rule):
    """The file of its root module. A rule that generates one gives it no extension, and the bootstrap has it in build/."""
    folder, _, file = rule.find("label[@name='root']").get("value").removeprefix("//").partition(":")
    return f"{folder}/{file}" if file.endswith((".rt", ".rs")) else f"build/{folder}/src/lib.rt"


rules = {it.get("name"): it for it in ET.parse(sys.argv[1]).getroot().findall("rule")}
listed = set()


def visit(label, above=()):
    if label in above:
        raise SystemExit(f"error: {label} depends on itself")
    if label in listed:
        return
    listed.add(label)
    folder, _, name = label.partition(":")
    full = f"{folder}:{name or folder.rpartition('/')[2]}"
    # A program with an image has its crate as another target.
    rule = rules.get(f"{full}.crate", rules.get(full))
    if rule is None or rule.find("label[@name='root']") is None:
        raise SystemExit(f"error: {full} isn't a crate")
    below = [it.get("value") for it in rule.findall("list[@name='deps']/label")]
    for dependency in below:
        visit(dependency, (*above, label))
    words = [short(full), root_of(rule), " ".join(map(short, below)), *options(rule, full.partition(":")[2])]
    print("crate", *map(quoted, words))


for label in sys.argv[2:]:
    folder, _, name = label.partition(":")
    visit(f"//{folder}:{name or folder.rpartition('/')[2]}")
PY
