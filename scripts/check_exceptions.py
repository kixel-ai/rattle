# SPDX-License-Identifier: Apache-2.0
"""Regenerate the complete inventory of exceptions to Rattle's proofs."""

import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
import difflib
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys

if sys.version_info < (3, 11):
    sys.exit("check-exceptions requires Python 3.11 or newer for tomllib")

import tomllib

LIST = Path("rattle/exceptions.txt")
BAZEL_LINES = (b"unproved-target ", b"unproved-module ", b"unproved-test ", b"build-axiom ")
HEADER = """# This lists the proof exceptions and Rust sources shipped with Rattle.
# Adding a line to `rattle/exceptions.txt` weakens what Rattle proves, so reviewers must attest the `trust_boundary` Ask first gate, name each added line and explain why it is needed.
# Regenerate this file with scripts/check-exceptions.sh --write.
"""


def files():
    names = subprocess.check_output([
        "git", "ls-files", "-z", "--cached", "--others", "--exclude-standard",
        "--", "rattle/", "antt/", "x86-model/",
    ])
    return names.decode().split("\0")[:-1]


def targets():
    attrs = "proved,axioms,unproved,keeps_tests,with_tests,generator_name,generator_function"
    output = subprocess.check_output([
        *shlex.split(os.getenv("BAZEL", "bazel")), "query",
        "kind(rule, //library/... + //compiler/... + //tools/... + //logic/...)",
        "--output=streamed_jsonproto", "--noproto:rule_inputs_and_outputs",
        "--proto:output_rule_attrs=" + attrs,
    ], cwd="rattle")
    if not output:
        sys.exit("Bazel returned no rules")
    found, tests, owners = Counter(), {}, {}
    for line in output.splitlines():
        rule = json.loads(line)["rule"]
        label = rule["name"]
        package = label.partition(":")[0]
        if {"tests", "examples"}.intersection(package.split("/")):
            continue
        a = {attr["name"]: attr for attr in rule.get("attribute", [])}
        # rules.bzl marks NAME.tests with keeps_tests. Dev and shim rules
        # repeat the crate, and both test harnesses belong to one rattle_test.
        kind = rule["ruleClass"]
        if kind in ("_dev", "_shims"):
            continue
        modules = Counter(a.get("unproved", {}).get("stringListValue", []))
        if a.get("keeps_tests", {}).get("booleanValue"):
            tests[label] = modules
            continue
        with_tests = a.get("with_tests", {}).get("stringValue")
        if with_tests == label.removesuffix(".crate") + ".tests":
            label = label.removesuffix(".crate")
        if a.get("generator_function", {}).get("stringValue") == "rattle_test":
            label = package + ":" + a["generator_name"]["stringValue"]
        if with_tests:
            owners[with_tests] = label, modules
        # A hosted binary puts the crate attributes on NAME.crate and any
        # foreign axioms on NAME. Keep shared entries once, including repeats.
        entries = []
        if kind == "_hosted_binary" or ("proved" in a and not a["proved"]["booleanValue"]):
            entries.append(f"unproved-target {label}")
        for key, entry in [("unproved", "unproved-module"), ("axioms", "build-axiom")]:
            for value in a.get(key, {}).get("stringListValue", []):
                entries.append(f"{entry} {label} {value}")
        if entries:
            found |= Counter(entries)
    # _with_tests appends unproved_tests to the main crate's unproved list.
    for target, modules in tests.items():
        label, inherited = owners[target]
        extra = modules - inherited
        if extra:
            found |= Counter(f"unproved-test {label} {name}" for name in extra.elements())
    return found.elements()


# Strip comments before matching declarations. Skip quoted diagnostics and
# character literals, and count nested block comments in both languages.
QUOTED = r'''"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)'|"'''
RATTLE = re.compile(r'//[^\n]*|/\*|r(#*)".*?"\1|' + QUOTED, re.S)
ANTT = re.compile(r'--[^\n]*|\{-|«[^»]*»|' + QUOTED, re.S)


def clean(path, text, antt=False):
    token = ANTT if antt else RATTLE
    start, end = ("{-", "-}") if antt else ("/*", "*/")
    blocks = re.compile(re.escape(start) + "|" + re.escape(end))
    pos = 0
    while match := token.search(text, pos):
        yield text[pos:match.start()]
        word = match[0]
        pos = match.end()
        if word == start:
            depth = 1
            for edge in blocks.finditer(text, pos):
                depth += 1 if edge[0] == start else -1
                if not depth:
                    pos = edge.end()
                    break
            else:
                sys.exit(f"{path}: unterminated comment")
        elif word == '"':
            sys.exit(f"{path}: unterminated string")
        elif word.startswith(('«', '"', 'r')):
            if antt:
                # Core files quote qualified names, surface files use «…».
                yield word if word.startswith('«') or path.endswith(".core.antt") else '""'
            else:
                literal = word.strip('r#')
                yield literal if literal in ('"Rust"', '"C"', '"Rattle"') else '""'
        yield " "
    yield text[pos:]


def foreign(path, code):
    for item in re.finditer(r'\bextern\s*"(Rust|C|)"\s*', code):
        if not item[1]:
            sys.exit(f"{path}: unrecognized extern ABI")
        abi = item[1].lower()
        rest = code[item.end():]
        if rest.startswith("{"):
            # Contracts contain their own braces, often before the next fn.
            depth = 1
            for part in re.finditer(r'[{}]|\b(?:fn|type|static)\s+(?:mut\s+)?((?:r#)?\w+)', rest[1:]):
                if part[1]:
                    if depth == 1:
                        yield f"extern-{abi} {path} {part[1]}"
                else:
                    depth += 1 if part[0] == "{" else -1
                    if not depth:
                        break
            else:
                sys.exit(f"{path}: unterminated extern block")
        elif fn := re.match(r"fn\s+((?:r#)?\w+)", rest):
            yield f"extern-{abi} {path} {fn[1]}"
        elif not re.match(r"fn\s*\(", rest):  # Function pointer type
            sys.exit(f"{path}: unrecognized extern declaration")


def scan(paths):
    entries, counts, declarations = [], Counter(), {}
    for path in paths:
        if path.startswith(("antt/bench/", "antt/docs/", "antt/fixtures/", "antt/tools/")):
            continue
        fixture = "/tests/" in path or "/examples/" in path
        if fixture and path.endswith((".antt", ".json")):
            continue
        if path.startswith(("rattle/tests/dialect/", "rattle/tests/ffi/", "rattle/tests/errors/dialect/",
                            "rattle/compiler/antt-facade/tests/")):
            continue
        if path.endswith(".rs") and re.match(r"rattle/(third_party/[^/]+/)?bootstrap/", path):
            continue
        with open(path, "rb") as file:
            text = file.read().decode("utf-8")
        if path.endswith("/antt-project.json"):
            axioms = json.loads(text).get("axioms", [])
            if not isinstance(axioms, list) or not all(isinstance(a, str) for a in axioms):
                sys.exit(f"{path}: expected a list of axiom names")
            entries.extend(f"project-axiom {path} {name}" for name in axioms)
        elif path.endswith(".antt"):
            if "axiom" not in text:
                continue
            # The prelude links to the same core axioms under third_party.
            if os.path.islink(path):
                path = str(Path(path).resolve(strict=True).relative_to(Path.cwd()))
            code = "".join(clean(path, text, antt=True))
            declarations[path] = re.findall(r'(?<![\w.-])axiom\s+(?:pub\s+)?(«[^»]+»|[^\s:{]+)', code)
        else:
            if fixture:
                folder = "/".join(path.rsplit("/", 1)[0].split("/", 3)[:3])
            if path.endswith(".rs"):
                if fixture:
                    counts[f"rust-source-files {folder}"] += 1
                else:
                    entries.append(f"rust-source {path}")
            if "dialect" not in text and (fixture or ("extern" not in text and "opaque_pointer" not in text)):
                continue
            code = "".join(clean(path, text))
            if re.search(r"#\s*!\s*\[\s*dialect\s*\(\s*Rust\s*\)\s*\]", code):
                if fixture:
                    counts[f"rust-dialect-files {folder}"] += 1
                else:
                    entries.append(f"rust-dialect {path}")
            if not fixture:
                for _ in re.finditer(r"#\s*\[\s*opaque_pointer\s*\]", code):
                    entries.append(f"opaque-pointer {path}")
                entries.extend(foreign(path, code))
    return entries, counts, declarations


def sources(fast):
    paths = []
    for path in files():
        if path.endswith((".antt", "/antt-project.json")) or (
            path.startswith("rattle/") and path.endswith((".rs", ".rt"))
        ):
            paths.append(path)
        elif fast and path.endswith("/Cargo.toml"):
            profiles(Path(path))
    # Stripe the file list to spread large proofs across processes. On the
    # Linux dev host 8/16/32 readers took 198/148/178 ms for 228 MB.
    workers = min(os.cpu_count() or 1, 16, len(paths))
    counts, declarations = Counter(), {}
    with ProcessPoolExecutor(workers) as pool:
        for entries, groups, names in pool.map(scan, (paths[i::workers] for i in range(workers))):
            yield from entries
            counts.update(groups)
            declarations.update(names)
    for group, count in counts.items():
        yield f"{group} {count}"
    for path, names in declarations.items():
        for name in names:
            yield f"antt-axiom {path} {name}"


def profiles(path):
    manifest = tomllib.loads(path.read_text("utf-8"))
    table = manifest.get("profile", {})
    if "workspace" not in manifest and not table and path != Path("antt/Cargo.toml"):
        return
    parents = {"test": "dev", "bench": "release"}
    for name in table.keys() | {"dev", "release"}:
        settings, packages, seen = {}, {}, set()
        current = name
        while current:
            if current in seen or current not in table.keys() | {"dev", "release", "test", "bench"}:
                sys.exit(f"{path}: invalid profile inheritance for {name}")
            seen.add(current)
            profile = table.get(current, {})
            settings = profile | settings
            for package, overrides in profile.get("package", {}).items():
                packages[package] = overrides | packages.get(package, {})
            current = profile.get("inherits", parents.get(current))
        dev = "dev" in seen
        debug = settings.get("debug-assertions", dev)
        if settings.get("overflow-checks", dev and debug) is not True or any(
            p.get("overflow-checks", True) is not True for p in packages.values()
        ):
            sys.exit(f"{path}: profile.{name} requires overflow-checks = true")
        appendvec = packages.get("*", {}) | packages.get("antt-appendvec", {})
        if appendvec.get("debug-assertions", debug) is not True:
            sys.exit(f"{path}: profile.{name} requires package.antt-appendvec.debug-assertions = true")


def skills():
    for root in (".agents/skills", ".claude/skills", "skills"):
        for skill in Path(root).iterdir():
            path = skill / "SKILL.md"
            header = path.read_text("utf-8").splitlines()
            if not header or header[0] != "---" or "---" not in header[1:]:
                sys.exit(f"{path}: missing front matter")
            fields = header[1:header.index("---", 1)]
            for key in ("name", "description"):
                if not any(re.match(key + r":\s+\S", line) for line in fields):
                    sys.exit(f"{path}: missing {key}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="regenerate rattle/exceptions.txt")
    mode.add_argument("--fast", action="store_true", help="check all non-Bazel entries, Cargo profiles and skills")
    args = parser.parse_args()
    if args.fast:
        skills()
    entries = list(sources(args.fast))
    if not args.fast:
        entries.extend(targets())
    if any("\n" in line or "\r" in line for line in entries):
        sys.exit("exception names must fit on a single line")
    expected = (HEADER + "".join(line + "\n" for line in sorted(entries))).encode()
    if args.write:
        LIST.write_bytes(expected)
    else:
        actual = LIST.read_bytes()
        if args.fast:
            actual = b"".join(line for line in actual.splitlines(True) if not line.startswith(BAZEL_LINES))
        if actual != expected:
            sys.stdout.writelines(difflib.unified_diff(
                actual.decode().splitlines(True), expected.decode().splitlines(True),
                fromfile=str(LIST), tofile="shipped exceptions",
            ))
            sys.exit("Review the changes and run scripts/check-exceptions.sh --write")


if __name__ == "__main__":
    main()
