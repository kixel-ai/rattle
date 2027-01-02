#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Fast, fail-closed repository invariants ratchet gate (Linux & macOS).

Enforces:
  1. No new AnTT `axiom` declarations in `.antt` files (or added `"axioms"` in
     `antt-project.json`) under shipped directories, outside `*/tests/**`.
     Moves of existing axioms are permitted.
  2. No new `#![dialect(Rust)]` or `.rs` Rattle crate sources (rename-aware,
     symlink-aware, excluding genuine Rust crates/fixtures and `rattle/tests/dialect/**`).
  3. No new `extern "Rust"` / `extern "C"` foreign items (or `#[opaque_pointer]`
     / proof-skipping attributes) in shipped Rattle code (moves permitted).
  4. No new `unproved`, `unproved_tests`, `proved = False`, `proves_on_build = False`,
     `axioms`, `rattle_join`, `provable_library`, or `provable_binary` in shipped
     `BUILD.bazel` files (including `rattle/tools/**`), evaluated via a fail-closed
     Starlark AST evaluator (never regex scraping).
  5. `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true`
     in every AnTT Cargo profile (including inherited and custom profiles).
  6. Intact `.agents/skills/`, `.claude/skills/`, and `skills/` directories/symlinks
     with readable `SKILL.md` YAML frontmatter (`name:` and `description:`).
  7. Checked-in allowlist (`scripts/invariants-allowlist.txt`) whose every newly
     added entry is printed for explicit review.

Fail-closed guarantees:
  - An unresolved merge base is always an error.
  - An unparsable BUILD.bazel, Cargo.toml, antt-project.json, .antt, or .rt/.rs
    file in scope is always an error.
  - An unknown BUILD.bazel macro/construct or unevaluable proof-sensitive
    attribute is always an error.
"""

from __future__ import annotations

import argparse
import ast
from collections import Counter
from dataclasses import dataclass, field
import json
import os
from pathlib import Path
import posixpath
import re
import subprocess
import sys
import time
from typing import Any

try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:  # pragma: no cover - macOS <3.11 fallback
    tomllib = None


ALLOWLIST_REL_PATH = "scripts/invariants-allowlist.txt"

ALLOWED_ALLOWLIST_KINDS = frozenset(
    {
        "antt-axiom",
        "antt-project-axiom",
        "build-axiom",
        "build-unproved",
        "build-unproved-test",
        "build-proved-false",
        "build-proves-on-build-false",
        "build-provable-rule",
        "build-rattle-join",
        "extern-rust",
        "extern-c",
        "rattle-attr",
        "rust-dialect",
        "rust-source",
    }
)

# Directories checked for AnTT axioms and antt-project.json axioms (outside */tests/**).
# Includes rattle/third_party/ because shipped rattle/logic and rattle/compiler .antt files
# symlink into rattle/third_party/**.
ANTT_AXIOM_ROOTS = (
    "antt/lib/",
    "antt/port/",
    "rattle/logic/",
    "rattle/library/",
    "rattle/compiler/",
    "rattle/reference/",
    "rattle/third_party/",
)

# Directories checked for #![dialect(Rust)] and new .rs Rattle crate files.
DIALECT_SCAN_ROOTS = (
    "rattle/compiler/",
    "rattle/library/",
    "rattle/tools/",
    "rattle/examples/",
    "rattle/tests/",
    "rattle/third_party/",
    "rattle/reference/tests/",
    "rattle/bazel/harness/",
)

# Genuine Rust crates/fixtures and dialect regression tests excluded from dialect/.rs checks.
DIALECT_EXCLUDED_PREFIXES = (
    "rattle/compiler/antt-facade/",
    "rattle/bootstrap/",
    "rattle/tests/ffi/",
    "rattle/tests/dialect/",
)

# Directories checked for shipped extern "Rust"/"C" items and proof-skipping Rattle attrs.
SHIPPED_RATTLE_ROOTS = (
    "rattle/library/",
    "rattle/compiler/",
    "rattle/logic/",
    "rattle/tools/",
    "rattle/bazel/",
    "rattle/third_party/",
)

SHIPPED_RATTLE_EXCLUDED_PREFIXES = (
    "rattle/compiler/antt-facade/",
    "rattle/bootstrap/",
)

# Directories checked for shipped BUILD.bazel proof/axiom ratchets (outside */tests/**).
SHIPPED_BUILD_ROOTS = (
    "rattle/library/",
    "rattle/compiler/",
    "rattle/logic/",
    "rattle/tools/",
    "rattle/bazel/",
)

# Bazel rules that control proving or axioms.
TRACKED_BAZEL_RULES: dict[tuple[str, str], str] = {
    ("//bazel:rules.bzl", "rattle_library"): "rattle_library",
    ("//bazel:rules.bzl", "rattle_binary"): "rattle_binary",
    ("//bazel:rules.bzl", "rattle_test"): "rattle_test",
    ("//bazel:rules.bzl", "rattle_join"): "rattle_join",
    ("//bazel:safety.bzl", "provable_library"): "provable_library",
    ("//bazel:safety.bzl", "provable_binary"): "provable_binary",
    ("//bazel:proofs.bzl", "rattle_logic"): "rattle_logic",
    ("//bazel:proofs.bzl", "checked_logic"): "checked_logic",
    ("//bazel:antt.bzl", "antt_library"): "antt_library",
    ("//bazel:antt.bzl", "antt_own_library"): "antt_own_library",
    ("//compiler/test-harness:defs.bzl", "printing_test"): "printing_test",
    ("//compiler/test-harness:defs.bzl", "unit_tests"): "unit_tests",
    ("//tests:defs.bzl", "program_test"): "program_test",
    ("//tests:defs.bzl", "joined_test"): "joined_test",
}

# Explicit allowlist of non-proving Bazel rules/macros permitted in shipped BUILD.bazel files.
SAFE_NATIVE_BAZEL_RULES = frozenset(
    {
        "alias",
        "config_setting",
        "exports_files",
        "filegroup",
        "genrule",
        "label_flag",
        "label_setting",
        "package",
        "sh_binary",
        "sh_test",
        "test_suite",
    }
)

SAFE_LOADED_BAZEL_RULES: frozenset[tuple[str, str]] = frozenset(
    {
        ("@bazel_skylib//rules:common_settings.bzl", "bool_flag"),
        ("@bazel_skylib//rules:common_settings.bzl", "int_flag"),
        ("@bazel_skylib//rules:common_settings.bzl", "string_flag"),
        ("@rules_cc//cc:cc_binary.bzl", "cc_binary"),
        ("@rules_cc//cc:cc_library.bzl", "cc_library"),
        ("@rules_cc//cc:cc_test.bzl", "cc_test"),
        ("@rules_cc//cc:defs.bzl", "cc_binary"),
        ("@rules_cc//cc:defs.bzl", "cc_library"),
        ("@rules_cc//cc:defs.bzl", "cc_test"),
        ("@rules_rust//rust:defs.bzl", "rust_binary"),
        ("@rules_rust//rust:defs.bzl", "rust_library"),
        ("@rules_rust//rust:defs.bzl", "rust_library_group"),
        ("@rules_rust//rust:defs.bzl", "rust_static_library"),
        ("@rules_rust//rust:defs.bzl", "rust_test"),
        ("@rules_shell//shell:sh_binary.bzl", "sh_binary"),
        ("@rules_shell//shell:sh_test.bzl", "sh_test"),
        ("//bazel:choice.bzl", "choice"),
        ("//bazel:limits.bzl", "limit"),
        ("//bazel:logic.bzl", "logic"),
        ("//bazel:logic.bzl", "logic_test"),
        ("//bazel:rules.bzl", "rattle_exports"),
        ("//bazel:settings.bzl", "build_int"),
        ("//bazel:trusted.bzl", "trusted_test"),
        ("//compiler/backend/abi/tables/listings:defs.bzl", "printed_crate"),
        ("//tests:defs.bzl", "errors_test"),
        ("//tests:defs.bzl", "run_test"),
        ("//tests:defs.bzl", "theorem_test"),
        ("//tests:defs.bzl", "verdict_test"),
        ("//tools/stack-depth:defs.bzl", "stack_test"),
    }
)


class InvariantParseError(Exception):
    """Raised when a file or construct cannot be parsed or evaluated fail-closed."""


# ---------------------------------------------------------------------------
# Path classification helpers
# ---------------------------------------------------------------------------


def has_tests_segment(rel_path: str) -> bool:
    """True if any directory component in rel_path is named `tests`."""
    parts = rel_path.split("/")
    return "tests" in parts[:-1]


def is_third_party_bootstrap(rel_path: str) -> bool:
    parts = rel_path.split("/")
    return len(parts) >= 4 and parts[0] == "rattle" and parts[1] == "third_party" and parts[3] == "bootstrap"


def is_in_antt_axiom_scope(rel_path: str) -> bool:
    return (
        rel_path.endswith(".antt")
        and any(rel_path.startswith(prefix) for prefix in ANTT_AXIOM_ROOTS)
        and not has_tests_segment(rel_path)
        and not is_third_party_bootstrap(rel_path)
    )


def is_in_antt_project_scope(rel_path: str) -> bool:
    return (
        posixpath.basename(rel_path) == "antt-project.json"
        and any(rel_path.startswith(prefix) for prefix in ANTT_AXIOM_ROOTS)
        and not has_tests_segment(rel_path)
        and not is_third_party_bootstrap(rel_path)
    )


def is_in_dialect_scope(rel_path: str) -> bool:
    if not (rel_path.endswith(".rt") or rel_path.endswith(".rs")):
        return False
    if not any(rel_path.startswith(prefix) for prefix in DIALECT_SCAN_ROOTS):
        return False
    if any(rel_path.startswith(prefix) for prefix in DIALECT_EXCLUDED_PREFIXES):
        return False
    if is_third_party_bootstrap(rel_path):
        return False
    return True


def is_in_shipped_rattle_scope(rel_path: str) -> bool:
    if not (rel_path.endswith(".rt") or rel_path.endswith(".rs")):
        return False
    if not any(rel_path.startswith(prefix) for prefix in SHIPPED_RATTLE_ROOTS):
        return False
    if any(rel_path.startswith(prefix) for prefix in SHIPPED_RATTLE_EXCLUDED_PREFIXES):
        return False
    if is_third_party_bootstrap(rel_path):
        return False
    if has_tests_segment(rel_path):
        return False
    return True


def is_in_shipped_build_scope(rel_path: str) -> bool:
    if posixpath.basename(rel_path) != "BUILD.bazel":
        return False
    if not any(rel_path.startswith(prefix) for prefix in SHIPPED_BUILD_ROOTS):
        return False
    if has_tests_segment(rel_path):
        return False
    return True


# ---------------------------------------------------------------------------
# Git & filesystem tree abstraction
# ---------------------------------------------------------------------------


def run_git(repo_root: Path, args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    proc = subprocess.run(
        ["git", *args],
        cwd=str(repo_root),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if check and proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", errors="replace").strip()
        raise InvariantParseError(f"git {' '.join(args)} failed: {stderr}")
    return proc


def resolve_merge_base(repo_root: Path, base_arg: str | None, head_arg: str | None) -> str:
    """Resolve merge base fail-closed; raises InvariantParseError if unresolved."""
    base_ref = base_arg or os.environ.get("QUEST_BASE") or os.environ.get("QUEST_LAND_BASE") or ""
    if not base_ref:
        for candidate in ("origin/main", "main"):
            probe = run_git(repo_root, ["rev-parse", "--verify", "--quiet", candidate], check=False)
            if probe.returncode == 0:
                base_ref = candidate
                break
    if not base_ref:
        raise InvariantParseError(
            "cannot resolve merge base: none of --base, QUEST_BASE, QUEST_LAND_BASE, "
            "origin/main, or main exists (failing closed)"
        )
    head_ref = head_arg or "HEAD"
    proc = run_git(repo_root, ["merge-base", base_ref, head_ref], check=False)
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", errors="replace").strip()
        raise InvariantParseError(
            f"cannot resolve merge base between '{base_ref}' and '{head_ref}': {stderr} (failing closed)"
        )
    sha = proc.stdout.decode("utf-8", errors="replace").strip()
    if not re.fullmatch(r"[0-9a-fA-F]{40}", sha):
        raise InvariantParseError(f"resolved merge base '{sha}' is not a valid 40-hex commit SHA (failing closed)")
    return sha


@dataclass
class TreeReader:
    """Reads files either from the working tree (rev=None) or a git commit (rev=sha)."""

    repo_root: Path
    rev: str | None
    _ls_tree_cache: dict[str, tuple[str, str]] | None = None
    _cat_proc: subprocess.Popen[bytes] | None = None

    def close(self) -> None:
        if self._cat_proc is not None:
            proc = self._cat_proc
            self._cat_proc = None
            try:
                if proc.stdin:
                    proc.stdin.close()
                proc.wait(timeout=5)
            except Exception:
                proc.kill()
                proc.wait()
            finally:
                if proc.stdout:
                    proc.stdout.close()
                if proc.stderr:
                    proc.stderr.close()

    def _cat_blob(self, obj_sha: str) -> bytes:
        if self._cat_proc is None:
            self._cat_proc = subprocess.Popen(
                ["git", "cat-file", "--batch"],
                cwd=str(self.repo_root),
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
        assert self._cat_proc.stdin is not None and self._cat_proc.stdout is not None
        self._cat_proc.stdin.write(f"{obj_sha}\n".encode("ascii"))
        self._cat_proc.stdin.flush()
        header = self._cat_proc.stdout.readline()
        if not header:
            raise InvariantParseError(f"git cat-file --batch closed unexpectedly reading {obj_sha}")
        parts = header.decode("ascii").strip().split(" ")
        if len(parts) < 3 or parts[1] == "missing":
            raise InvariantParseError(f"git object {obj_sha} missing in {self.rev}")
        size = int(parts[2])
        data = self._cat_proc.stdout.read(size)
        trailing = self._cat_proc.stdout.read(1)  # '\n'
        if len(data) != size or trailing != b"\n":
            raise InvariantParseError(f"truncated git cat-file output for {obj_sha}")
        return data

    def _ensure_tree_index(self) -> dict[str, tuple[str, str]]:
        if self._ls_tree_cache is not None:
            return self._ls_tree_cache
        assert self.rev is not None
        proc = run_git(self.repo_root, ["ls-tree", "-r", "-z", self.rev])
        index: dict[str, tuple[str, str]] = {}
        for entry in proc.stdout.split(b"\0"):
            if not entry:
                continue
            meta, path_bytes = entry.split(b"\t", 1)
            parts = meta.decode("ascii").split(" ")
            mode, obj_sha = parts[0], parts[2]
            index[path_bytes.decode("utf-8", errors="surrogateescape")] = (mode, obj_sha)
        self._ls_tree_cache = index
        return index

    def exists(self, rel_path: str) -> bool:
        if self.rev is None:
            p = self.repo_root / rel_path
            return p.exists() or p.is_symlink()
        return rel_path in self._ensure_tree_index()

    def list_files(self, prefixes: tuple[str, ...] | None = None) -> list[str]:
        if self.rev is not None:
            keys = self._ensure_tree_index().keys()
            if prefixes is None:
                return sorted(keys)
            return sorted(k for k in keys if any(k.startswith(p) for p in prefixes))
        out: list[str] = []
        skip_dirs = {".git", "target"}
        roots: list[Path]
        if prefixes is None:
            roots = [self.repo_root]
        else:
            roots = []
            for p in prefixes:
                cand = self.repo_root / p.rstrip("/")
                if cand.is_file():
                    out.append(p.rstrip("/"))
                elif cand.is_dir():
                    roots.append(cand)
        for walk_root in roots:
            for dirpath, dirnames, filenames in os.walk(walk_root, followlinks=False):
                rel_dir = os.path.relpath(dirpath, self.repo_root)
                if rel_dir == ".":
                    rel_dir = ""
                else:
                    rel_dir = rel_dir.replace(os.sep, "/")
                pruned: list[str] = []
                for d in dirnames:
                    full_rel = f"{rel_dir}/{d}" if rel_dir else d
                    if d in skip_dirs or full_rel == "rattle/build" or d.startswith("bazel-"):
                        continue
                    pruned.append(d)
                dirnames[:] = pruned
                for name in filenames:
                    rel = f"{rel_dir}/{name}" if rel_dir else name
                    out.append(rel)
        out.sort()
        return out

    def read_text(self, rel_path: str, *, follow_symlinks: bool = True) -> str | None:
        """Read UTF-8 file text, following repo symlinks. Returns None if absent."""
        if self.rev is None:
            full = self.repo_root / rel_path
            if not full.exists() and not full.is_symlink():
                return None
            if full.is_symlink():
                if not follow_symlinks:
                    return os.readlink(full)
                if not full.exists():
                    raise InvariantParseError(f"{rel_path}: dangling symlink -> {os.readlink(full)}")
            if full.is_dir():
                return None
            try:
                return full.read_text(encoding="utf-8")
            except UnicodeDecodeError as exc:
                raise InvariantParseError(f"{rel_path}: invalid UTF-8 ({exc})") from exc

        index = self._ensure_tree_index()
        cur = rel_path
        seen: set[str] = set()
        for _ in range(16):
            if cur not in index:
                return None
            mode, obj_sha = index[cur]
            if mode == "120000" and follow_symlinks:
                if cur in seen:
                    raise InvariantParseError(f"{rel_path}: symlink loop at {cur}")
                seen.add(cur)
                target = self._cat_blob(obj_sha).decode("utf-8")
                if target.startswith("/"):
                    raise InvariantParseError(f"{rel_path}: absolute symlink target '{target}' in git tree")
                resolved = posixpath.normpath(posixpath.join(posixpath.dirname(cur), target))
                if resolved.startswith("../") or resolved == "..":
                    raise InvariantParseError(f"{rel_path}: symlink escapes repository ('{target}')")
                cur = resolved
                continue
            if mode.startswith("16"):  # gitlink/submodule
                return None
            raw = self._cat_blob(obj_sha)
            try:
                return raw.decode("utf-8")
            except UnicodeDecodeError as exc:
                raise InvariantParseError(f"{rel_path}: invalid UTF-8 at {self.rev} ({exc})") from exc
        raise InvariantParseError(f"{rel_path}: symlink depth exceeded")


@dataclass(frozen=True)
class DiffEntry:
    status: str  # "A", "M", "D", "R", "C", "T"
    old_path: str | None
    new_path: str | None


def collect_diff(repo_root: Path, base_sha: str, head_ref: str | None) -> list[DiffEntry]:
    """Collect rename-aware diff entries between base_sha and working tree (or head_ref)."""
    cmd = ["diff", "-M", "--name-status", "-z", base_sha]
    if head_ref is not None:
        cmd.append(head_ref)
    proc = run_git(repo_root, cmd)
    tokens = proc.stdout.split(b"\0")
    entries: list[DiffEntry] = []
    i = 0
    while i < len(tokens):
        tok = tokens[i]
        if not tok:
            i += 1
            continue
        status_str = tok.decode("ascii")
        code = status_str[0]
        if code in ("R", "C"):
            old_p = tokens[i + 1].decode("utf-8", errors="surrogateescape")
            new_p = tokens[i + 2].decode("utf-8", errors="surrogateescape")
            entries.append(DiffEntry(code, old_p, new_p))
            i += 3
        elif code == "D":
            old_p = tokens[i + 1].decode("utf-8", errors="surrogateescape")
            entries.append(DiffEntry("D", old_p, None))
            i += 2
        elif code == "A":
            new_p = tokens[i + 1].decode("utf-8", errors="surrogateescape")
            entries.append(DiffEntry("A", None, new_p))
            i += 2
        else:
            p = tokens[i + 1].decode("utf-8", errors="surrogateescape")
            entries.append(DiffEntry(code, p, p))
            i += 2

    if head_ref is None:
        untracked = run_git(repo_root, ["ls-files", "--others", "--exclude-standard", "-z"]).stdout
        seen_new = {e.new_path for e in entries if e.new_path is not None}
        for raw in untracked.split(b"\0"):
            if not raw:
                continue
            p = raw.decode("utf-8", errors="surrogateescape")
            if p not in seen_new:
                entries.append(DiffEntry("A", None, p))
    return entries


# ---------------------------------------------------------------------------
# Allowlist parsing & reporting
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class AllowlistEntry:
    kind: str
    key: str
    raw_line: str


def parse_allowlist(text: str | None, path: str = ALLOWLIST_REL_PATH) -> list[AllowlistEntry]:
    if text is None:
        return []
    entries: list[AllowlistEntry] = []
    for lineno, raw in enumerate(text.splitlines(), 1):
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        # Split optional trailing `# reason` comment
        body = stripped.split("#", 1)[0].strip()
        parts = body.split()
        if len(parts) != 2:
            raise InvariantParseError(
                f"{path}:{lineno}: invalid allowlist entry {raw!r}; expected '<kind> <key> [# reason]'"
            )
        kind, key = parts
        if kind not in ALLOWED_ALLOWLIST_KINDS:
            raise InvariantParseError(
                f"{path}:{lineno}: unknown allowlist kind {kind!r} (allowed: {', '.join(sorted(ALLOWED_ALLOWLIST_KINDS))})"
            )
        if "*" in key or "?" in key or "[" in key:
            raise InvariantParseError(
                f"{path}:{lineno}: wildcards are forbidden in allowlist key {key!r}"
            )
        entries.append(AllowlistEntry(kind=kind, key=key, raw_line=stripped))
    return entries


# ---------------------------------------------------------------------------
# Check 1: AnTT lexer & axiom extractor (mirrors antt-elab/src/token.rs)
# ---------------------------------------------------------------------------

ANTT_DELIMITERS = frozenset("(){}⦃⦄.;,@\"«»")


def _antt_is_name_char(ch: str) -> bool:
    return not ch.isspace() and ch not in ANTT_DELIMITERS


def _antt_dashes_begin_comment(src: str, at: int) -> bool:
    if at == 0:
        return True
    prev = src[at - 1]
    return prev in (" ", "\n", "\r", "\t") or (prev in ANTT_DELIMITERS and prev != "«")


def _antt_scan_byte_literal(src: str, at: int) -> int | None:
    """Match AnTT byte literal `b'...'` at `at` (mirrors token::byte_at)."""
    n = len(src)
    if at + 2 >= n or src[at] != "b" or src[at + 1] != "'":
        return None
    if at > 0:
        prev = src[at - 1]
        if _antt_is_name_char(prev) or prev in (".", "«"):
            return None
    j = at + 2
    if j >= n:
        return None
    if src[j] == "\\":
        j += 1
        if j >= n:
            return None
        esc = src[j]
        if esc == "x":
            if j + 2 >= n or not all(c in "0123456789abcdefABCDEF" for c in src[j + 1 : j + 3]):
                return None
            j += 3
        elif esc in ("\\", "'", '"', "n", "r", "t", "0"):
            j += 1
        else:
            return None
    else:
        if src[j] in ("'", "\n", "\r"):
            return None
        j += 1
    if j >= n or src[j] != "'":
        return None
    end = j + 1
    if end < n and _antt_is_name_char(src[end]):
        return None
    return end


@dataclass(frozen=True)
class AnttToken:
    kind: str  # "AXIOM", "WORD", "NAME", "STR", "LIT", "DELIM"
    text: str
    line: int
    col: int


_ANTT_TOKEN_RE = re.compile(
    r"""
      (?P<WS>\s+)
    | (?P<BLOCK_OPEN>\{-)
    | (?P<STR>"(?:\\[^\n]|[^"\\\n])*")
    | (?P<BAD_STR>")
    | (?P<ESC>«[^»\n]*»)
    | (?P<BAD_ESC>«)
    | (?P<DELIM>[(){}⦃⦄.;,@»])
    | (?P<WORD>[^\s(){}⦃⦄.;,@"«»]+)
    """,
    re.VERBOSE,
)

_ANTT_BLOCK_RE = re.compile(r"\{-|-\}")


def lex_antt(src: str, path: str) -> list[AnttToken]:
    """Lex AnTT source with faithful comment, string, byte-literal, and escape handling."""
    tokens: list[AnttToken] = []
    n = len(src)
    i = 0
    line = 1
    line_start = 0

    while i < n:
        # Check line comment `--` before regex word match
        if src[i] == "-" and i + 1 < n and src[i + 1] == "-" and _antt_dashes_begin_comment(src, i):
            nl = src.find("\n", i)
            i = n if nl == -1 else nl
            continue

        # Check byte literal `b'...'` before regex word match (so `b'"'` doesn't open a string)
        if src[i] == "b" and i + 1 < n and src[i + 1] == "'":
            end = _antt_scan_byte_literal(src, i)
            if end is not None:
                tokens.append(AnttToken("LIT", src[i:end], line, i - line_start))
                i = end
                continue

        m = _ANTT_TOKEN_RE.match(src, i)
        if m is None:
            raise InvariantParseError(f"{path}:{line}: unexpected character {src[i]!r}")
        kind = m.lastgroup
        end = m.end()
        if kind == "WS":
            chunk = m.group()
            nl = chunk.count("\n")
            if nl:
                line += nl
                line_start = i + chunk.rfind("\n") + 1
            i = end
            continue
        if kind == "BLOCK_OPEN":
            start_line = line
            depth = 1
            pos = end
            while depth > 0:
                bm = _ANTT_BLOCK_RE.search(src, pos)
                if bm is None:
                    raise InvariantParseError(f"{path}:{start_line}: unclosed AnTT block comment '{{-'")
                if bm.group() == "{-":
                    depth += 1
                else:
                    depth -= 1
                pos = bm.end()
            chunk = src[i:pos]
            nl = chunk.count("\n")
            if nl:
                line += nl
                line_start = i + chunk.rfind("\n") + 1
            i = pos
            continue
        if kind == "BAD_STR":
            raise InvariantParseError(f"{path}:{line}: unclosed AnTT string literal")
        if kind == "BAD_ESC":
            raise InvariantParseError(f"{path}:{line}: unclosed AnTT escaped name '«'")
        col = i - line_start
        text = m.group()
        if kind == "STR":
            tokens.append(AnttToken("STR", text, line, col))
        elif kind == "ESC":
            tokens.append(AnttToken("NAME", text, line, col))
        elif kind == "DELIM":
            tokens.append(AnttToken("DELIM", text, line, col))
        else:
            # WORD: check qualified segment (M.axiom / .axiom / axiom.M) vs standalone `axiom`
            preceded_by_dot = i > 0 and src[i - 1] == "."
            followed_by_dot_name = (
                end + 1 < n and src[end] == "." and (_antt_is_name_char(src[end + 1]) or src[end + 1] == "«")
            )
            if text == "axiom" and not preceded_by_dot and not followed_by_dot_name:
                tokens.append(AnttToken("AXIOM", text, line, col))
            else:
                tokens.append(AnttToken("WORD", text, line, col))
        i = end

    return tokens


@dataclass(frozen=True)
class AnttAxiomDecl:
    name: str
    signature: tuple[str, ...]
    line: int


_ANTT_SCAN_RE = re.compile(r"\{-|--|\"|«|b'|axiom")
_ANTT_STR_RE = re.compile(r'"(?:\\[^\n]|[^"\\\n])*"')
_ANTT_ESC_RE = re.compile(r"«[^»\n]*»")


def extract_antt_axioms(src: str, path: str) -> list[AnttAxiomDecl]:
    """Extract every `axiom` declaration from an AnTT file (C-speed scan, fail-closed)."""
    n = len(src)
    pos = 0
    axiom_offsets: list[int] = []

    while pos < n:
        m = _ANTT_SCAN_RE.search(src, pos)
        if m is None:
            break
        start = m.start()
        tok = m.group()

        if tok == "{-":
            depth = 1
            cur = m.end()
            while depth > 0:
                bm = _ANTT_BLOCK_RE.search(src, cur)
                if bm is None:
                    line = src.count("\n", 0, start) + 1
                    raise InvariantParseError(f"{path}:{line}: unclosed AnTT block comment '{{-'")
                depth += 1 if bm.group() == "{-" else -1
                cur = bm.end()
            pos = cur
            continue

        if tok == "--":
            if _antt_dashes_begin_comment(src, start):
                nl = src.find("\n", start)
                pos = n if nl == -1 else nl
            else:
                pos = m.end()
            continue

        if tok == '"':
            sm = _ANTT_STR_RE.match(src, start)
            if sm is None:
                line = src.count("\n", 0, start) + 1
                raise InvariantParseError(f"{path}:{line}: unclosed AnTT string literal")
            pos = sm.end()
            continue

        if tok == "«":
            em = _ANTT_ESC_RE.match(src, start)
            if em is None:
                line = src.count("\n", 0, start) + 1
                raise InvariantParseError(f"{path}:{line}: unclosed AnTT escaped name '«'")
            pos = em.end()
            continue

        if tok == "b'":
            end = _antt_scan_byte_literal(src, start)
            pos = end if end is not None else m.end()
            continue

        # tok == "axiom"
        end = m.end()
        left_ok = start == 0 or (not _antt_is_name_char(src[start - 1]) and src[start - 1] != ".")
        right_ok = (end == n or not _antt_is_name_char(src[end])) and not (
            end + 1 < n and src[end] == "." and (_antt_is_name_char(src[end + 1]) or src[end + 1] == "«")
        )
        if left_ok and right_ok:
            axiom_offsets.append(start)
        pos = end

    if not axiom_offsets:
        return []

    # File contains at least one real `axiom` keyword: run full token extraction.
    tokens = lex_antt(src, path)
    axioms: list[AnttAxiomDecl] = []
    idx = 0
    total = len(tokens)
    while idx < total:
        tok = tokens[idx]
        if tok.kind != "AXIOM":
            idx += 1
            continue
        sig_tokens: list[AnttToken] = []
        j = idx + 1
        while j < total:
            nxt = tokens[j]
            if nxt.line > tok.line and nxt.col <= tok.col:
                break
            sig_tokens.append(nxt)
            j += 1
        name_idx = 0
        if name_idx < len(sig_tokens) and sig_tokens[name_idx].kind == "WORD" and sig_tokens[name_idx].text == "pub":
            name_idx += 1
        if name_idx < len(sig_tokens) and sig_tokens[name_idx].kind in ("WORD", "NAME"):
            raw_name = sig_tokens[name_idx].text
            name = raw_name[1:-1] if raw_name.startswith("«") and raw_name.endswith("»") else raw_name
        else:
            name = "<unnamed>"
        axioms.append(
            AnttAxiomDecl(
                name=name,
                signature=tuple(t.text for t in sig_tokens),
                line=tok.line,
            )
        )
        idx = j
    return axioms


def extract_antt_project_axioms(src: str, path: str) -> list[str]:
    """Extract the `axioms` array from an `antt-project.json` file (fail-closed)."""
    try:
        data = json.loads(src)
    except json.JSONDecodeError as exc:
        raise InvariantParseError(f"{path}: invalid JSON ({exc})") from exc
    if not isinstance(data, dict):
        raise InvariantParseError(f"{path}: expected JSON object")
    if "axioms" not in data:
        return []
    axioms = data["axioms"]
    if not isinstance(axioms, list) or not all(isinstance(x, str) for x in axioms):
        raise InvariantParseError(f"{path}: 'axioms' must be a list of strings")
    return axioms


# ---------------------------------------------------------------------------
# Check 2: Rattle / Rust lexer, dialect, extern blocks, and proof-skipping attrs
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class RattleToken:
    kind: str  # "IDENT", "STR", "CHAR", "PUNCT"
    text: str
    line: int
    str_value: str | None = None


def _is_rattle_ident_start(ch: str) -> bool:
    return ch == "_" or ch.isalpha()


def _is_rattle_ident_cont(ch: str) -> bool:
    return ch == "_" or ch.isalnum()


def _decode_rattle_quoted_string(raw: str) -> str:
    """Decode a plain Rust/Rattle double-quoted string literal."""
    inner = raw[1:-1]
    out: list[str] = []
    i = 0
    n = len(inner)
    while i < n:
        if inner[i] == "\\" and i + 1 < n:
            nxt = inner[i + 1]
            mapping = {"n": "\n", "r": "\r", "t": "\t", "0": "\0", "\\": "\\", '"': '"', "'": "'"}
            if nxt in mapping:
                out.append(mapping[nxt])
                i += 2
                continue
        out.append(inner[i])
        i += 1
    return "".join(out)


def lex_rattle(src: str, path: str) -> list[RattleToken]:
    """Lex Rattle (.rt/.rs) source skipping comments, strings, raw strings, and char literals."""
    tokens: list[RattleToken] = []
    n = len(src)
    i = 0
    line = 1

    def advance(k: int) -> None:
        nonlocal i, line
        line += src.count("\n", i, i + k)
        i += k

    # Optional UTF-8 BOM and Rust/Rattle shebang (`#!` not starting an inner attribute `#![`)
    if i < n and src[i] == "\ufeff":
        advance(1)
    if src[i : i + 2] == "#!":
        j = i + 2
        while j < n and src[j] in (" ", "\t"):
            j += 1
        if j >= n or src[j] != "[":
            nl = src.find("\n", i)
            advance((n - i) if nl == -1 else (nl - i + 1))

    while i < n:
        ch = src[i]
        if ch.isspace():
            advance(1)
            continue

        # Line comment //
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            nl = src.find("\n", i)
            advance((n - i) if nl == -1 else (nl - i))
            continue

        # Nestable block comment /* ... */
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            start_line = line
            depth = 1
            advance(2)
            while i < n and depth > 0:
                if src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    advance(2)
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    advance(2)
                else:
                    advance(1)
            if depth != 0:
                raise InvariantParseError(f"{path}:{start_line}: unclosed block comment '/*'")
            continue

        # Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        raw_prefix = 0
        if ch == "r":
            raw_prefix = 1
        elif ch in ("b", "c") and i + 1 < n and src[i + 1] == "r":
            raw_prefix = 2
        if raw_prefix:
            j = i + raw_prefix
            hashes = 0
            while j < n and src[j] == "#":
                hashes += 1
                j += 1
            if j < n and src[j] == '"':
                start_line = line
                content_start = j + 1
                closing = '"' + ("#" * hashes)
                end_pos = src.find(closing, content_start)
                if end_pos == -1:
                    raise InvariantParseError(f"{path}:{start_line}: unclosed raw string literal")
                val = src[content_start:end_pos]
                total_len = (end_pos + len(closing)) - i
                tokens.append(RattleToken("STR", src[i : i + total_len], start_line, str_value=val))
                advance(total_len)
                continue

        # Byte / C string literal: b"..." or c"..."
        if ch in ("b", "c") and i + 1 < n and src[i + 1] == '"':
            start_line = line
            start_i = i
            advance(2)
            closed = False
            while i < n:
                if src[i] == "\\":
                    if i + 1 >= n:
                        break
                    advance(2)
                elif src[i] == '"':
                    advance(1)
                    closed = True
                    break
                else:
                    advance(1)
            if not closed:
                raise InvariantParseError(f"{path}:{start_line}: unclosed prefixed string literal")
            raw = src[start_i:i]
            tokens.append(RattleToken("STR", raw, start_line, str_value=_decode_rattle_quoted_string(raw[1:])))
            continue

        # Plain string literal "..."
        if ch == '"':
            start_line = line
            start_i = i
            advance(1)
            closed = False
            while i < n:
                if src[i] == "\\":
                    if i + 1 >= n:
                        break
                    advance(2)
                elif src[i] == '"':
                    advance(1)
                    closed = True
                    break
                else:
                    advance(1)
            if not closed:
                raise InvariantParseError(f"{path}:{start_line}: unclosed string literal")
            raw = src[start_i:i]
            tokens.append(RattleToken("STR", raw, start_line, str_value=_decode_rattle_quoted_string(raw)))
            continue

        # Byte literal b'...'
        if ch == "b" and i + 1 < n and src[i + 1] == "'":
            j = _match_rattle_char_after_quote(src, i + 2)
            if j is not None:
                tokens.append(RattleToken("CHAR", src[i:j], line))
                advance(j - i)
                continue

        # Char literal '...' (without breaking lifetimes 'a or AnTT primed idents x')
        if ch == "'":
            j = _match_rattle_char_after_quote(src, i + 1)
            if j is not None:
                tokens.append(RattleToken("CHAR", src[i:j], line))
                advance(j - i)
                continue
            tokens.append(RattleToken("PUNCT", "'", line))
            advance(1)
            continue

        # Identifier (including raw identifier r#ident)
        if ch == "r" and i + 2 < n and src[i + 1] == "#" and _is_rattle_ident_start(src[i + 2]):
            start_line = line
            start_i = i
            advance(2)
            while i < n and _is_rattle_ident_cont(src[i]):
                advance(1)
            tokens.append(RattleToken("IDENT", src[start_i:i], start_line))
            continue

        if _is_rattle_ident_start(ch):
            start_line = line
            start_i = i
            advance(1)
            while i < n and _is_rattle_ident_cont(src[i]):
                advance(1)
            tokens.append(RattleToken("IDENT", src[start_i:i], start_line))
            continue

        # Punctuation / other character
        tokens.append(RattleToken("PUNCT", ch, line))
        advance(1)

    return tokens


def _match_rattle_char_after_quote(src: str, pos: int) -> int | None:
    """If a valid Rust/Rattle char/byte literal body stands at `pos`, return index past closing `'`."""
    n = len(src)
    if pos >= n:
        return None
    if src[pos] == "\\":
        j = pos + 1
        if j >= n:
            return None
        esc = src[j]
        if esc == "x":
            if j + 3 < n and all(c in "0123456789abcdefABCDEF" for c in src[j + 1 : j + 3]) and src[j + 3] == "'":
                return j + 4
            return None
        if esc == "u" and j + 1 < n and src[j + 1] == "{":
            close_brace = src.find("}", j + 2)
            if close_brace != -1 and close_brace + 1 < n and src[close_brace + 1] == "'":
                return close_brace + 2
            return None
        if j + 1 < n and src[j + 1] == "'":
            return j + 2
        return None
    if src[pos] not in ("'", "\n", "\r") and pos + 1 < n and src[pos + 1] == "'":
        return pos + 2
    return None


@dataclass(frozen=True)
class ForeignItem:
    abi: str  # "Rust" or "C"
    kind: str  # "fn", "type", "static"
    name: str
    opaque_pointer: bool = False

    def allowlist_kind(self) -> str:
        return "extern-rust" if self.abi == "Rust" else "extern-c"

    def allowlist_subkey(self) -> str:
        suffix = ":opaque_pointer" if self.opaque_pointer else ""
        return f"{self.kind}:{self.name}{suffix}"


@dataclass
class RattleAnalysis:
    has_rust_dialect: bool = False
    dialect_lines: list[int] = field(default_factory=list)
    foreign_items: list[tuple[ForeignItem, int]] = field(default_factory=list)
    forbidden_attrs: list[tuple[str, int]] = field(default_factory=list)
    standalone_opaque_pointer_lines: list[int] = field(default_factory=list)


def _match_balanced_group(tokens: list[RattleToken], open_idx: int, open_ch: str, close_ch: str, path: str) -> int:
    """Return index of matching closing bracket token, failing closed if unclosed."""
    depth = 1
    j = open_idx + 1
    total = len(tokens)
    while j < total and depth > 0:
        if tokens[j].kind == "PUNCT" and tokens[j].text == open_ch:
            depth += 1
        elif tokens[j].kind == "PUNCT" and tokens[j].text == close_ch:
            depth -= 1
            if depth == 0:
                return j
        j += 1
    raise InvariantParseError(f"{path}:{tokens[open_idx].line}: unclosed '{open_ch}'")


def _tokens_contain_dialect_rust(tokens: list[RattleToken]) -> bool:
    for i in range(len(tokens) - 3):
        if (
            tokens[i].kind == "IDENT"
            and tokens[i].text == "dialect"
            and tokens[i + 1].kind == "PUNCT"
            and tokens[i + 1].text == "("
            and tokens[i + 2].kind == "IDENT"
            and tokens[i + 2].text == "Rust"
            and tokens[i + 3].kind == "PUNCT"
            and tokens[i + 3].text == ")"
        ):
            return True
    return False


def _parse_extern_block_items(
    tokens: list[RattleToken],
    start_idx: int,
    end_idx: int,
    abi: str,
    path: str,
) -> list[tuple[ForeignItem, int]]:
    """Parse every item inside `extern "<abi>" { ... }` fail-closed."""
    items: list[tuple[ForeignItem, int]] = []
    i = start_idx
    opaque_pointer = False
    while i < end_idx:
        tok = tokens[i]
        # Skip empty semicolons
        if tok.kind == "PUNCT" and tok.text == ";":
            i += 1
            continue
        # Outer attribute #[...]
        if tok.kind == "PUNCT" and tok.text == "#" and i + 1 < end_idx:
            if tokens[i + 1].kind == "PUNCT" and tokens[i + 1].text == "[":
                close = _match_balanced_group(tokens, i + 1, "[", "]", path)
                if close >= end_idx:
                    raise InvariantParseError(f"{path}:{tok.line}: attribute crosses extern block boundary")
                inner = tokens[i + 2 : close]
                if inner and inner[0].kind == "IDENT" and inner[0].text == "opaque_pointer":
                    opaque_pointer = True
                i = close + 1
                continue
            if (
                tokens[i + 1].kind == "PUNCT"
                and tokens[i + 1].text == "!"
                and i + 2 < end_idx
                and tokens[i + 2].kind == "PUNCT"
                and tokens[i + 2].text == "["
            ):
                close = _match_balanced_group(tokens, i + 2, "[", "]", path)
                i = close + 1
                continue

        # Visibility: pub or pub(...)
        if tok.kind == "IDENT" and tok.text == "pub":
            i += 1
            if i < end_idx and tokens[i].kind == "PUNCT" and tokens[i].text == "(":
                i = _match_balanced_group(tokens, i, "(", ")", path) + 1
            continue

        # Modifiers: safe, unsafe, const, async, default, final
        if tok.kind == "IDENT" and tok.text in ("safe", "unsafe", "const", "async", "default", "final"):
            i += 1
            continue

        # Item keyword: fn / type / static
        if tok.kind == "IDENT" and tok.text in ("fn", "type", "static"):
            kind = tok.text
            item_line = tok.line
            i += 1
            if kind == "static" and i < end_idx and tokens[i].kind == "IDENT" and tokens[i].text == "mut":
                i += 1
            if i >= end_idx or tokens[i].kind != "IDENT":
                raise InvariantParseError(
                    f"{path}:{item_line}: expected identifier after '{kind}' in extern \"{abi}\" block"
                )
            name = tokens[i].text
            items.append((ForeignItem(abi=abi, kind=kind, name=name, opaque_pointer=opaque_pointer), item_line))
            opaque_pointer = False
            i += 1
            # Advance past the rest of the item until `;` (respecting balanced delimiters).
            while i < end_idx:
                t = tokens[i]
                if t.kind == "PUNCT" and t.text == ";":
                    i += 1
                    break
                if t.kind == "PUNCT" and t.text == "(":
                    i = _match_balanced_group(tokens, i, "(", ")", path) + 1
                    continue
                if t.kind == "PUNCT" and t.text == "[":
                    i = _match_balanced_group(tokens, i, "[", "]", path) + 1
                    continue
                if t.kind == "PUNCT" and t.text == "{":
                    # Contract clauses like `requires { ... }` or `ensures { ... }` appear before `;`
                    i = _match_balanced_group(tokens, i, "{", "}", path) + 1
                    continue
                i += 1
            continue

        raise InvariantParseError(
            f"{path}:{tok.line}: unexpected token {tok.text!r} inside extern \"{abi}\" block (failing closed)"
        )
    return items


def analyze_rattle_source(src: str, path: str, *, check_foreign: bool) -> RattleAnalysis:
    """Analyze a Rattle (.rt/.rs) file for dialect(Rust), extern blocks, and proof-skipping attrs."""
    tokens = lex_rattle(src, path)
    result = RattleAnalysis()
    total = len(tokens)
    i = 0
    while i < total:
        tok = tokens[i]
        # Attribute: #[...] or #![...]
        if tok.kind == "PUNCT" and tok.text == "#":
            is_inner = False
            bracket_idx = -1
            if i + 1 < total and tokens[i + 1].kind == "PUNCT" and tokens[i + 1].text == "[":
                bracket_idx = i + 1
            elif (
                i + 2 < total
                and tokens[i + 1].kind == "PUNCT"
                and tokens[i + 1].text == "!"
                and tokens[i + 2].kind == "PUNCT"
                and tokens[i + 2].text == "["
            ):
                is_inner = True
                bracket_idx = i + 2

            if bracket_idx != -1:
                close = _match_balanced_group(tokens, bracket_idx, "[", "]", path)
                inner = tokens[bracket_idx + 1 : close]
                if inner and inner[0].kind == "IDENT":
                    attr_name = inner[0].text
                    if attr_name == "dialect" and _tokens_contain_dialect_rust(inner):
                        result.has_rust_dialect = True
                        result.dialect_lines.append(tok.line)
                    elif attr_name == "cfg_attr" and _tokens_contain_dialect_rust(inner):
                        result.has_rust_dialect = True
                        result.dialect_lines.append(tok.line)
                    elif check_foreign and attr_name == "opaque_pointer":
                        result.standalone_opaque_pointer_lines.append(tok.line)
                i = close + 1
                continue

        # extern ["<ABI>"] { ... }
        if check_foreign and tok.kind == "IDENT" and tok.text == "extern":
            if i + 1 < total and tokens[i + 1].kind == "PUNCT" and tokens[i + 1].text == "{":
                close = _match_balanced_group(tokens, i + 1, "{", "}", path)
                block_items = _parse_extern_block_items(tokens, i + 2, close, "C", path)
                result.foreign_items.extend(block_items)
                i = close + 1
                continue
            if (
                i + 2 < total
                and tokens[i + 1].kind == "STR"
                and tokens[i + 2].kind == "PUNCT"
                and tokens[i + 2].text == "{"
            ):
                abi = tokens[i + 1].str_value
                close = _match_balanced_group(tokens, i + 2, "{", "}", path)
                if abi == "Rattle":
                    # Internal linked Rattle declarations (proved at link time), not foreign code.
                    i = close + 1
                    continue
                if abi in ("Rust", "C"):
                    block_items = _parse_extern_block_items(tokens, i + 3, close, abi, path)
                    result.foreign_items.extend(block_items)
                    i = close + 1
                    continue
                raise InvariantParseError(
                    f"{path}:{tok.line}: unknown foreign ABI extern {abi!r} block (failing closed)"
                )
        i += 1
    return result


# ---------------------------------------------------------------------------
# Check 3: Fail-closed Starlark AST evaluator for BUILD.bazel
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class _OpaqueValue:
    desc: str


@dataclass(frozen=True)
class BuildTargetInfo:
    name: str
    rule_kind: str
    unproved: tuple[str, ...] = ()
    unproved_tests: tuple[str, ...] = ()
    axioms: tuple[str, ...] = ()
    proved: bool = True
    proves_on_build: bool = True
    line: int = 0

    @property
    def is_provable_rule(self) -> bool:
        return self.rule_kind in ("provable_library", "provable_binary")

    @property
    def is_rattle_join(self) -> bool:
        return self.rule_kind in ("rattle_join", "joined_test")


def _canonicalize_bzl_label(raw_label: str, build_rel_path: str) -> str:
    """Resolve package-relative `:foo.bzl` against `rattle/<pkg>/BUILD.bazel` -> `//<pkg>:foo.bzl`."""
    if raw_label.startswith("@") or raw_label.startswith("//"):
        return raw_label
    if raw_label.startswith(":"):
        pkg = posixpath.dirname(build_rel_path)
        if pkg.startswith("rattle/"):
            pkg = pkg[len("rattle/") :]
        elif pkg == "rattle":
            pkg = ""
        return f"//{pkg}{raw_label}"
    return raw_label


def _bzl_label_to_repo_path(canonical_label: str) -> str | None:
    if not canonical_label.startswith("//"):
        return None
    rest = canonical_label[2:]
    if ":" not in rest:
        return None
    pkg, filename = rest.split(":", 1)
    if pkg:
        return f"rattle/{pkg}/{filename}"
    return f"rattle/{filename}"


class StarlarkEvaluator:
    """Deterministic, fail-closed Starlark subset evaluator for shipped BUILD.bazel files."""

    def __init__(
        self,
        tree: TreeReader,
        path: str,
        bzl_const_cache: dict[str, dict[str, Any]],
        _loading_bzl: frozenset[str] = frozenset(),
    ) -> None:
        self.tree = tree
        self.path = path
        self.bzl_const_cache = bzl_const_cache
        self._loading_bzl = _loading_bzl
        self.env: dict[str, Any] = {}
        self.loaded: dict[str, tuple[str, str]] = {}
        self.targets: dict[str, BuildTargetInfo] = {}

    def _err(self, node: ast.AST, msg: str) -> InvariantParseError:
        lineno = getattr(node, "lineno", 0)
        return InvariantParseError(f"{self.path}:{lineno}: {msg}")

    def _load_bzl_constants(self, canonical_label: str) -> dict[str, Any]:
        if canonical_label in self.bzl_const_cache:
            return self.bzl_const_cache[canonical_label]
        if canonical_label in self._loading_bzl:
            raise InvariantParseError(f"{self.path}: cyclic .bzl load of {canonical_label!r} (failing closed)")
        repo_path = _bzl_label_to_repo_path(canonical_label)
        consts: dict[str, Any] = {}
        if repo_path is not None:
            text = self.tree.read_text(repo_path)
            if text is not None:
                try:
                    mod = ast.parse(text, filename=repo_path)
                except SyntaxError as exc:
                    raise InvariantParseError(f"{repo_path}:{exc.lineno}: syntax error: {exc.msg}") from exc
                sub = StarlarkEvaluator(
                    self.tree,
                    repo_path,
                    self.bzl_const_cache,
                    _loading_bzl=self._loading_bzl | {canonical_label},
                )
                for stmt in mod.body:
                    if isinstance(stmt, ast.Expr) and isinstance(stmt.value, ast.Call):
                        if isinstance(stmt.value.func, ast.Name) and stmt.value.func.id == "load":
                            sub._exec_load(stmt.value)
                    elif isinstance(stmt, ast.Assign):
                        try:
                            val = sub._eval_expr(stmt.value, allow_opaque=True)
                        except InvariantParseError:
                            continue
                        if not isinstance(val, _OpaqueValue):
                            for tgt in stmt.targets:
                                if isinstance(tgt, ast.Name):
                                    sub.env[tgt.id] = val
                                    consts[tgt.id] = val
        self.bzl_const_cache[canonical_label] = consts
        return consts

    def _exec_load(self, call: ast.Call) -> None:
        if not call.args:
            raise self._err(call, "load() requires a .bzl label")
        label_val = self._eval_expr(call.args[0], allow_opaque=False)
        if not isinstance(label_val, str):
            raise self._err(call.args[0], "load() target must be a string literal")
        canonical = _canonicalize_bzl_label(label_val, self.path)
        for arg in call.args[1:]:
            sym = self._eval_expr(arg, allow_opaque=False)
            if not isinstance(sym, str):
                raise self._err(arg, "load() symbol must be a string literal")
            self.loaded[sym] = (canonical, sym)
        for kw in call.keywords:
            if kw.arg is None:
                raise self._err(call, "load() does not allow **kwargs")
            sym = self._eval_expr(kw.value, allow_opaque=False)
            if not isinstance(sym, str):
                raise self._err(kw.value, "load() alias target must be a string literal")
            self.loaded[kw.arg] = (canonical, sym)

    def run(self, src: str) -> dict[str, BuildTargetInfo]:
        try:
            tree = ast.parse(src, filename=self.path)
        except SyntaxError as exc:
            raise InvariantParseError(f"{self.path}:{exc.lineno}: unparsable BUILD.bazel: {exc.msg}") from exc
        for stmt in tree.body:
            self._exec_stmt(stmt)
        return self.targets

    def _exec_stmt(self, stmt: ast.stmt) -> None:
        if isinstance(stmt, ast.Pass):
            return
        if isinstance(stmt, ast.Expr):
            # Ignore module docstrings
            if isinstance(stmt.value, ast.Constant) and isinstance(stmt.value.value, str):
                return
            if isinstance(stmt.value, ast.Call) and isinstance(stmt.value.func, ast.Name) and stmt.value.func.id == "load":
                self._exec_load(stmt.value)
                return
            self._eval_expr(stmt.value, allow_opaque=True)
            return
        if isinstance(stmt, ast.Assign):
            val = self._eval_expr(stmt.value, allow_opaque=True)
            for tgt in stmt.targets:
                self._assign_target(tgt, val)
            return
        if isinstance(stmt, ast.AugAssign):
            if not isinstance(stmt.target, ast.Name):
                raise self._err(stmt, "unsupported augmented assignment target in BUILD.bazel")
            cur = self._lookup_name(stmt.target)
            rhs = self._eval_expr(stmt.value, allow_opaque=True)
            self.env[stmt.target.id] = self._apply_binop(stmt, stmt.op, cur, rhs)
            return
        raise self._err(stmt, f"unsupported statement {type(stmt).__name__} in BUILD.bazel (failing closed)")

    def _assign_target(self, target: ast.expr, value: Any) -> None:
        if isinstance(target, ast.Name):
            self.env[target.id] = value
            return
        if isinstance(target, (ast.Tuple, ast.List)):
            if not isinstance(value, (list, tuple)) or len(value) != len(target.elts):
                raise self._err(target, "unpacking mismatch in BUILD.bazel")
            for sub_t, sub_v in zip(target.elts, value):
                self._assign_target(sub_t, sub_v)
            return
        raise self._err(target, f"unsupported assignment target {type(target).__name__} in BUILD.bazel")

    def _lookup_name(self, node: ast.Name) -> Any:
        name = node.id
        if name in self.env:
            return self.env[name]
        if name in self.loaded:
            canonical, sym = self.loaded[name]
            consts = self._load_bzl_constants(canonical)
            if sym in consts:
                return consts[sym]
            return _OpaqueValue(f"loaded({canonical}:{sym})")
        raise self._err(node, f"undefined variable {name!r} in BUILD.bazel (failing closed)")

    def _apply_binop(self, node: ast.AST, op: ast.operator, left: Any, right: Any) -> Any:
        if isinstance(left, _OpaqueValue) or isinstance(right, _OpaqueValue):
            return _OpaqueValue(f"binop({left}, {right})")
        try:
            if isinstance(op, ast.Add):
                return left + right
            if isinstance(op, ast.Sub):
                return left - right
            if isinstance(op, ast.Mult):
                return left * right
            if isinstance(op, ast.FloorDiv):
                return left // right
            if isinstance(op, ast.Mod):
                return left % right
            if isinstance(op, ast.BitOr):
                if isinstance(left, dict) and isinstance(right, dict):
                    merged = dict(left)
                    merged.update(right)
                    return merged
                return left | right
        except Exception as exc:
            raise self._err(node, f"cannot evaluate operator {type(op).__name__}: {exc}") from exc
        raise self._err(node, f"unsupported binary operator {type(op).__name__} in BUILD.bazel")

    def _eval_expr(self, node: ast.expr, *, allow_opaque: bool) -> Any:
        val = self._eval_expr_inner(node)
        if not allow_opaque and isinstance(val, _OpaqueValue):
            raise self._err(node, f"cannot statically evaluate expression ({val.desc}) in BUILD.bazel (failing closed)")
        return val

    def _eval_expr_inner(self, node: ast.expr) -> Any:
        if isinstance(node, ast.Constant):
            return node.value
        if isinstance(node, ast.Name):
            return self._lookup_name(node)
        if isinstance(node, ast.List):
            return [self._eval_expr_inner(e) for e in node.elts]
        if isinstance(node, ast.Tuple):
            return tuple(self._eval_expr_inner(e) for e in node.elts)
        if isinstance(node, ast.Dict):
            out: dict[Any, Any] = {}
            for k_node, v_node in zip(node.keys, node.values):
                if k_node is None:
                    unpacked = self._eval_expr(v_node, allow_opaque=False)
                    if not isinstance(unpacked, dict):
                        raise self._err(v_node, "dict unpacking requires a dict")
                    out.update(unpacked)
                else:
                    k = self._eval_expr(k_node, allow_opaque=False)
                    out[k] = self._eval_expr_inner(v_node)
            return out
        if isinstance(node, ast.UnaryOp):
            operand = self._eval_expr_inner(node.operand)
            if isinstance(operand, _OpaqueValue):
                return _OpaqueValue(f"unary({operand.desc})")
            if isinstance(node.op, ast.Not):
                return not operand
            if isinstance(node.op, ast.USub):
                return -operand
            if isinstance(node.op, ast.UAdd):
                return +operand
            raise self._err(node, f"unsupported unary operator {type(node.op).__name__}")
        if isinstance(node, ast.BinOp):
            left = self._eval_expr_inner(node.left)
            right = self._eval_expr_inner(node.right)
            return self._apply_binop(node, node.op, left, right)
        if isinstance(node, ast.BoolOp):
            if isinstance(node.op, ast.And):
                res: Any = True
                for v in node.values:
                    res = self._eval_expr(v, allow_opaque=False)
                    if not res:
                        return res
                return res
            if isinstance(node.op, ast.Or):
                res = False
                for v in node.values:
                    res = self._eval_expr(v, allow_opaque=False)
                    if res:
                        return res
                return res
            raise self._err(node, f"unsupported boolean operator {type(node.op).__name__}")
        if isinstance(node, ast.Compare):
            left = self._eval_expr(node.left, allow_opaque=False)
            for op, comp_node in zip(node.ops, node.comparators):
                right = self._eval_expr(comp_node, allow_opaque=False)
                if isinstance(op, ast.Eq):
                    ok = left == right
                elif isinstance(op, ast.NotEq):
                    ok = left != right
                elif isinstance(op, ast.In):
                    ok = left in right
                elif isinstance(op, ast.NotIn):
                    ok = left not in right
                elif isinstance(op, ast.Lt):
                    ok = left < right
                elif isinstance(op, ast.LtE):
                    ok = left <= right
                elif isinstance(op, ast.Gt):
                    ok = left > right
                elif isinstance(op, ast.GtE):
                    ok = left >= right
                else:
                    raise self._err(node, f"unsupported comparison {type(op).__name__}")
                if not ok:
                    return False
                left = right
            return True
        if isinstance(node, ast.IfExp):
            cond = self._eval_expr(node.test, allow_opaque=False)
            return self._eval_expr_inner(node.body if cond else node.orelse)
        if isinstance(node, ast.Subscript):
            base = self._eval_expr_inner(node.value)
            if isinstance(base, _OpaqueValue):
                return _OpaqueValue(f"sub({base.desc})")
            if isinstance(node.slice, ast.Slice):
                lo = self._eval_expr(node.slice.lower, allow_opaque=False) if node.slice.lower else None
                hi = self._eval_expr(node.slice.upper, allow_opaque=False) if node.slice.upper else None
                st = self._eval_expr(node.slice.step, allow_opaque=False) if node.slice.step else None
                return base[lo:hi:st]
            key = self._eval_expr(node.slice, allow_opaque=False)
            try:
                return base[key]
            except Exception as exc:
                raise self._err(node, f"subscript failed: {exc}") from exc
        if isinstance(node, ast.ListComp):
            return self._eval_listcomp(node)
        if isinstance(node, ast.Call):
            return self._eval_call(node)
        raise self._err(node, f"unsupported Starlark expression {type(node).__name__} in BUILD.bazel (failing closed)")

    def _eval_listcomp(self, node: ast.ListComp) -> list[Any]:
        saved_env = dict(self.env)
        results: list[Any] = []

        def run_gen(gen_idx: int) -> None:
            if gen_idx == len(node.generators):
                results.append(self._eval_expr_inner(node.elt))
                return
            gen = node.generators[gen_idx]
            iterable = self._eval_expr(gen.iter, allow_opaque=False)
            if not isinstance(iterable, (list, tuple, dict, str)):
                raise self._err(gen.iter, f"cannot iterate over {type(iterable).__name__} in list comprehension")
            for item in iterable:
                self._assign_target(gen.target, item)
                if all(bool(self._eval_expr(cond, allow_opaque=False)) for cond in gen.ifs):
                    run_gen(gen_idx + 1)

        try:
            run_gen(0)
        finally:
            self.env = saved_env
        return results

    def _eval_call(self, call: ast.Call) -> Any:
        # Built-in method calls on concrete values: str.format/replace/split/strip/removeprefix/removesuffix, dict.get/keys/values/items
        if isinstance(call.func, ast.Attribute):
            recv = self._eval_expr_inner(call.func.value)
            method = call.func.attr
            if isinstance(recv, _OpaqueValue):
                return _OpaqueValue(f"{recv.desc}.{method}(...)")
            pos_args, kw_args = self._eval_call_args(call, allow_opaque=True)
            if any(isinstance(a, _OpaqueValue) for a in pos_args) or any(
                isinstance(v, _OpaqueValue) for v in kw_args.values()
            ):
                return _OpaqueValue(f"method.{method}(...)")
            if isinstance(recv, str) and method in (
                "format",
                "replace",
                "split",
                "strip",
                "lstrip",
                "rstrip",
                "removeprefix",
                "removesuffix",
                "startswith",
                "endswith",
                "join",
                "lower",
                "upper",
            ):
                return getattr(recv, method)(*pos_args, **kw_args)
            if isinstance(recv, dict) and method in ("get", "keys", "values", "items"):
                res = getattr(recv, method)(*pos_args, **kw_args)
                return list(res) if method in ("keys", "values", "items") else res
            raise self._err(call, f"unsupported method call {type(recv).__name__}.{method}() in BUILD.bazel (failing closed)")

        if not isinstance(call.func, ast.Name):
            raise self._err(call, "unsupported dynamic call in BUILD.bazel (failing closed)")

        fn_name = call.func.id

        # Pure Starlark expression built-ins
        if fn_name in ("glob", "select"):
            # Still evaluate arguments so nested rule calls/syntax are checked, but return opaque value.
            self._eval_call_args(call, allow_opaque=True)
            return _OpaqueValue(f"{fn_name}(...)")
        if fn_name == "Label":
            pos_args, kw_args = self._eval_call_args(call, allow_opaque=False)
            if len(pos_args) == 1 and isinstance(pos_args[0], str) and not kw_args:
                return pos_args[0]
            raise self._err(call, "Label() requires a single string argument")
        if fn_name in ("sorted", "list", "tuple", "dict", "len", "str", "bool", "int", "range", "zip", "enumerate"):
            pos_args, kw_args = self._eval_call_args(call, allow_opaque=False)
            res = {
                "sorted": sorted,
                "list": list,
                "tuple": tuple,
                "dict": dict,
                "len": len,
                "str": str,
                "bool": bool,
                "int": int,
                "range": lambda *a: list(range(*a)),
                "zip": lambda *a: list(zip(*a)),
                "enumerate": lambda *a: list(enumerate(*a)),
            }[fn_name](*pos_args, **kw_args)
            return res

        # Rule/macro calls
        if fn_name in self.loaded:
            loaded_key = self.loaded[fn_name]
            if loaded_key in TRACKED_BAZEL_RULES:
                rule_kind = TRACKED_BAZEL_RULES[loaded_key]
                self._record_tracked_target(call, rule_kind)
                return None
            if loaded_key in SAFE_LOADED_BAZEL_RULES:
                self._eval_call_args(call, allow_opaque=True)
                return None
            raise self._err(
                call,
                f"unknown/untracked macro '{fn_name}' loaded from '{loaded_key[0]}' "
                f"(symbol '{loaded_key[1]}') in BUILD.bazel (failing closed)",
            )

        if fn_name in SAFE_NATIVE_BAZEL_RULES:
            self._eval_call_args(call, allow_opaque=True)
            return None

        raise self._err(call, f"unknown rule or macro '{fn_name}' in BUILD.bazel (failing closed)")

    def _eval_call_args(self, call: ast.Call, *, allow_opaque: bool) -> tuple[list[Any], dict[str, Any]]:
        pos_args: list[Any] = []
        for arg in call.args:
            if isinstance(arg, ast.Starred):
                seq = self._eval_expr(arg.value, allow_opaque=False)
                if not isinstance(seq, (list, tuple)):
                    raise self._err(arg, "*args must evaluate to a list or tuple")
                pos_args.extend(seq)
            else:
                pos_args.append(self._eval_expr(arg, allow_opaque=allow_opaque))
        kw_args: dict[str, Any] = {}
        for kw in call.keywords:
            if kw.arg is None:
                mapping = self._eval_expr(kw.value, allow_opaque=False)
                if not isinstance(mapping, dict):
                    raise self._err(kw.value, "**kwargs must evaluate to a dict")
                for k, v in mapping.items():
                    if not isinstance(k, str):
                        raise self._err(kw.value, "**kwargs keys must be strings")
                    kw_args[k] = v
            else:
                kw_args[kw.arg] = self._eval_expr(kw.value, allow_opaque=allow_opaque)
        return pos_args, kw_args

    def _require_str(self, node: ast.AST, val: Any, attr_name: str) -> str:
        if isinstance(val, _OpaqueValue):
            raise self._err(node, f"cannot statically evaluate attribute '{attr_name}' ({val.desc}) (failing closed)")
        if not isinstance(val, str):
            raise self._err(node, f"attribute '{attr_name}' must evaluate to a string, got {val!r}")
        return val

    def _require_bool(self, node: ast.AST, val: Any, attr_name: str) -> bool:
        if isinstance(val, _OpaqueValue):
            raise self._err(node, f"cannot statically evaluate attribute '{attr_name}' ({val.desc}) (failing closed)")
        if not isinstance(val, bool):
            raise self._err(node, f"attribute '{attr_name}' must evaluate to a bool, got {val!r}")
        return val

    def _require_str_list(self, node: ast.AST, val: Any, attr_name: str) -> tuple[str, ...]:
        if isinstance(val, _OpaqueValue):
            raise self._err(node, f"cannot statically evaluate attribute '{attr_name}' ({val.desc}) (failing closed)")
        if not isinstance(val, (list, tuple)):
            raise self._err(node, f"attribute '{attr_name}' must evaluate to a list of strings, got {val!r}")
        out: list[str] = []
        for elem in val:
            if isinstance(elem, _OpaqueValue):
                raise self._err(node, f"cannot statically evaluate element of '{attr_name}' ({elem.desc}) (failing closed)")
            if not isinstance(elem, str):
                raise self._err(node, f"element of '{attr_name}' must evaluate to a string, got {elem!r}")
            out.append(elem)
        return tuple(out)

    def _record_tracked_target(self, call: ast.Call, rule_kind: str) -> None:
        pos_args, kw_args = self._eval_call_args(call, allow_opaque=True)
        # Positional arg 0 is `name` across all tracked rules.
        if "name" in kw_args:
            name = self._require_str(call, kw_args["name"], "name")
        elif pos_args:
            name = self._require_str(call, pos_args[0], "name")
        else:
            raise self._err(call, f"{rule_kind}() missing required 'name' attribute")

        unproved = self._require_str_list(call, kw_args["unproved"], "unproved") if "unproved" in kw_args else ()
        unproved_tests = (
            self._require_str_list(call, kw_args["unproved_tests"], "unproved_tests")
            if "unproved_tests" in kw_args
            else ()
        )
        axioms = self._require_str_list(call, kw_args["axioms"], "axioms") if "axioms" in kw_args else ()
        proved = self._require_bool(call, kw_args["proved"], "proved") if "proved" in kw_args else True
        proves_on_build = (
            self._require_bool(call, kw_args["proves_on_build"], "proves_on_build")
            if "proves_on_build" in kw_args
            else True
        )

        if name in self.targets:
            raise self._err(call, f"duplicate target name {name!r} in BUILD.bazel")
        self.targets[name] = BuildTargetInfo(
            name=name,
            rule_kind=rule_kind,
            unproved=unproved,
            unproved_tests=unproved_tests,
            axioms=axioms,
            proved=proved,
            proves_on_build=proves_on_build,
            line=call.lineno,
        )


def parse_build_bazel(
    tree: TreeReader,
    path: str,
    bzl_const_cache: dict[str, dict[str, Any]],
) -> dict[str, BuildTargetInfo]:
    text = tree.read_text(path)
    if text is None:
        return {}
    evaluator = StarlarkEvaluator(tree, path, bzl_const_cache)
    return evaluator.run(text)


# ---------------------------------------------------------------------------
# Check 4: AnTT Cargo profile invariants
# ---------------------------------------------------------------------------


def _parse_toml_fallback(src: str, path: str) -> dict[str, Any]:
    """Minimal fail-closed TOML parser fallback for Python <3.11 (supports tables, dotted keys, bool/int/str/list)."""
    root: dict[str, Any] = {}
    cur: dict[str, Any] = root

    def ensure_table(base: dict[str, Any], parts: list[str]) -> dict[str, Any]:
        node = base
        for p in parts:
            nxt = node.setdefault(p, {})
            if not isinstance(nxt, dict):
                raise InvariantParseError(f"{path}: invalid TOML: conflicting table key {p!r}")
            node = nxt
        return node

    def strip_comment(line: str) -> str:
        in_str: str | None = None
        escaped = False
        for idx, ch in enumerate(line):
            if in_str:
                if escaped:
                    escaped = False
                elif ch == "\\" and in_str == '"':
                    escaped = True
                elif ch == in_str:
                    in_str = None
            else:
                if ch in ('"', "'"):
                    in_str = ch
                elif ch == "#":
                    return line[:idx]
        return line

    def parse_key_parts(raw_key: str) -> list[str]:
        parts: list[str] = []
        buf: list[str] = []
        in_q: str | None = None
        for ch in raw_key.strip():
            if in_q:
                if ch == in_q:
                    in_q = None
                else:
                    buf.append(ch)
            elif ch in ('"', "'"):
                in_q = ch
            elif ch == ".":
                parts.append("".join(buf).strip())
                buf = []
            else:
                buf.append(ch)
        if in_q:
            raise InvariantParseError(f"{path}: invalid TOML: unclosed quote in key {raw_key!r}")
        parts.append("".join(buf).strip())
        return [p for p in parts if p]

    lines = src.splitlines()
    idx = 0
    while idx < len(lines):
        raw = strip_comment(lines[idx]).strip()
        idx += 1
        if not raw:
            continue
        if raw.startswith("[[") and raw.endswith("]]"):
            parts = parse_key_parts(raw[2:-2])
            parent = ensure_table(root, parts[:-1])
            arr = parent.setdefault(parts[-1], [])
            if not isinstance(arr, list):
                raise InvariantParseError(f"{path}:{idx}: invalid TOML: conflicting array table {raw}")
            item: dict[str, Any] = {}
            arr.append(item)
            cur = item
            continue
        if raw.startswith("[") and raw.endswith("]"):
            parts = parse_key_parts(raw[1:-1])
            cur = ensure_table(root, parts)
            continue
        if "=" not in raw:
            raise InvariantParseError(f"{path}:{idx}: invalid TOML: malformed line {raw!r}")
        k_raw, v_raw = raw.split("=", 1)
        v_raw = v_raw.strip()
        # Handle multiline [...] arrays or {...} inline tables
        while (v_raw.count("[") > v_raw.count("]") or v_raw.count("{") > v_raw.count("}")) and idx < len(lines):
            v_raw += " " + strip_comment(lines[idx]).strip()
            idx += 1
        parts = parse_key_parts(k_raw)
        target = ensure_table(cur, parts[:-1])
        target[parts[-1]] = _parse_toml_value_fallback(v_raw, path, idx)
    return root


def _split_toml_top_level(text: str) -> list[str]:
    """Split a TOML list/inline-table body by top-level commas (respecting quotes and nested []/{})."""
    parts: list[str] = []
    buf: list[str] = []
    depth = 0
    in_str: str | None = None
    escaped = False
    for ch in text:
        if in_str:
            buf.append(ch)
            if escaped:
                escaped = False
            elif ch == "\\" and in_str == '"':
                escaped = True
            elif ch == in_str:
                in_str = None
        else:
            if ch in ('"', "'"):
                in_str = ch
                buf.append(ch)
            elif ch in ("[", "{"):
                depth += 1
                buf.append(ch)
            elif ch in ("]", "}"):
                depth -= 1
                buf.append(ch)
            elif ch == "," and depth == 0:
                item = "".join(buf).strip()
                if item:
                    parts.append(item)
                buf = []
            else:
                buf.append(ch)
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return parts


def _parse_toml_value_fallback(val: str, path: str, lineno: int) -> Any:
    if val == "true":
        return True
    if val == "false":
        return False
    if (val.startswith('"') and val.endswith('"')) or (val.startswith("'") and val.endswith("'")):
        return val[1:-1]
    if re.fullmatch(r"-?[0-9_]+", val):
        return int(val.replace("_", ""))
    if val.startswith("[") and val.endswith("]"):
        inner = val[1:-1].strip()
        if not inner:
            return []
        return [_parse_toml_value_fallback(x, path, lineno) for x in _split_toml_top_level(inner)]
    if val.startswith("{") and val.endswith("}"):
        inner = val[1:-1].strip()
        out: dict[str, Any] = {}
        if not inner:
            return out
        for pair in _split_toml_top_level(inner):
            if "=" not in pair:
                raise InvariantParseError(f"{path}:{lineno}: invalid TOML: malformed inline table entry {pair!r}")
            k, v = pair.split("=", 1)
            out[k.strip().strip('"').strip("'")] = _parse_toml_value_fallback(v.strip(), path, lineno)
        return out
    return val


def parse_toml(src: str, path: str) -> dict[str, Any]:
    if tomllib is not None:
        try:
            return tomllib.loads(src)
        except Exception as exc:
            raise InvariantParseError(f"{path}: invalid TOML ({exc})") from exc
    return _parse_toml_fallback(src, path)


def is_antt_profile_manifest(rel_path: str, data: dict[str, Any], raw_text: str) -> bool:
    """Identify Cargo.toml manifests that define or build AnTT profiles."""
    if rel_path == "antt/Cargo.toml":
        return True
    if rel_path.startswith("rattle/bootstrap/image/") and rel_path.endswith("/Cargo.toml"):
        if "profile" in data or "workspace" in data:
            return True
    if "profile" in data:
        if rel_path.startswith("antt/"):
            return True
        # Any other manifest in the repo defining [profile.*] while depending on antt-* crates
        deps = data.get("dependencies", {})
        ws_deps = data.get("workspace", {}).get("dependencies", {}) if isinstance(data.get("workspace"), dict) else {}
        if any(str(k).startswith("antt-") for k in deps) or any(str(k).startswith("antt-") for k in ws_deps):
            return True
        if "antt-appendvec" in raw_text or "antt-elab" in raw_text or "antt-judge" in raw_text:
            return True
    return False


def check_antt_cargo_profiles(tree: TreeReader, extra_cargo_paths: set[str] | None = None) -> list[str]:
    """Assert overflow-checks = true and package.antt-appendvec.debug-assertions = true in every AnTT Cargo profile."""
    errors: list[str] = []
    cargo_set = {
        p
        for p in tree.list_files(prefixes=("antt/", "rattle/bootstrap/image/"))
        if posixpath.basename(p) == "Cargo.toml"
    }
    if extra_cargo_paths:
        cargo_set.update(p for p in extra_cargo_paths if posixpath.basename(p) == "Cargo.toml")
    cargo_files = sorted(cargo_set)
    found_antt_root = False

    for rel_path in cargo_files:
        raw = tree.read_text(rel_path)
        if raw is None:
            continue
        # Only parse manifests that could be relevant (or all Cargo.toml under antt/ and bootstrap/image/)
        if not (
            rel_path == "antt/Cargo.toml"
            or rel_path.startswith("antt/")
            or rel_path.startswith("rattle/bootstrap/image/")
            or "[profile" in raw
        ):
            continue
        data = parse_toml(raw, rel_path)
        if not is_antt_profile_manifest(rel_path, data, raw):
            continue
        if rel_path == "antt/Cargo.toml":
            found_antt_root = True

        profiles = data.get("profile", {})
        if not isinstance(profiles, dict):
            raise InvariantParseError(f"{rel_path}: [profile] must be a table")

        # Built-in Cargo profile defaults: (default_parent, default_debug_assertions, default_overflow_checks)
        builtin_defaults: dict[str, tuple[str | None, bool, bool]] = {
            "dev": (None, True, True),
            "test": ("dev", True, True),
            "release": (None, False, False),
            "bench": ("release", False, False),
        }
        all_profile_names = sorted(set(builtin_defaults.keys()) | set(profiles.keys()))

        # name -> (debug_assertions, overflow_checks, explicit_overflow, appendvec_dbg, explicit_appendvec_dbg)
        resolved: dict[str, tuple[bool, bool, bool, bool, bool]] = {}

        def resolve_profile(name: str, stack: set[str]) -> tuple[bool, bool, bool, bool, bool]:
            if name in resolved:
                return resolved[name]
            if name in stack:
                raise InvariantParseError(f"{rel_path}: cycle in [profile.{name}].inherits")
            stack.add(name)

            cfg = profiles.get(name, {})
            if not isinstance(cfg, dict):
                raise InvariantParseError(f"{rel_path}: [profile.{name}] must be a table")

            if "inherits" in cfg:
                parent_name = cfg["inherits"]
                if not isinstance(parent_name, str):
                    raise InvariantParseError(f"{rel_path}: [profile.{name}].inherits must be a string")
                if parent_name not in builtin_defaults and parent_name not in profiles:
                    raise InvariantParseError(
                        f"{rel_path}: [profile.{name}] inherits unknown profile {parent_name!r}"
                    )
                p_dbg, p_ovf, p_ovf_exp, p_app, p_app_exp = resolve_profile(parent_name, stack)
            elif name in builtin_defaults:
                parent_name, def_dbg, def_ovf = builtin_defaults[name]
                if parent_name is not None:
                    p_dbg, p_ovf, p_ovf_exp, p_app, p_app_exp = resolve_profile(parent_name, stack)
                else:
                    p_dbg, p_ovf, p_ovf_exp, p_app, p_app_exp = def_dbg, def_ovf, False, def_dbg, False
            else:
                raise InvariantParseError(
                    f"{rel_path}: custom [profile.{name}] is missing 'inherits' (failing closed)"
                )

            if "debug-assertions" in cfg:
                if not isinstance(cfg["debug-assertions"], bool):
                    raise InvariantParseError(f"{rel_path}: [profile.{name}].debug-assertions must be a bool")
                eff_dbg = cfg["debug-assertions"]
            else:
                eff_dbg = p_dbg

            if "overflow-checks" in cfg:
                if not isinstance(cfg["overflow-checks"], bool):
                    raise InvariantParseError(f"{rel_path}: [profile.{name}].overflow-checks must be a bool")
                eff_ovf = cfg["overflow-checks"]
                eff_ovf_exp = True
            elif "debug-assertions" in cfg and not eff_dbg and not p_ovf_exp:
                # In Cargo, disabling debug-assertions on a dev-derived profile disables default overflow-checks,
                # whereas setting debug-assertions = true on release does NOT enable overflow-checks.
                eff_ovf = False
                eff_ovf_exp = False
            else:
                eff_ovf = p_ovf
                eff_ovf_exp = p_ovf_exp

            # Check package.antt-appendvec.debug-assertions and package."*".debug-assertions
            pkg_table = cfg.get("package", {})
            if pkg_table and not isinstance(pkg_table, dict):
                raise InvariantParseError(f"{rel_path}: [profile.{name}.package] must be a table")
            appendvec_cfg = pkg_table.get("antt-appendvec", {}) if isinstance(pkg_table, dict) else {}
            if appendvec_cfg and not isinstance(appendvec_cfg, dict):
                raise InvariantParseError(f"{rel_path}: [profile.{name}.package.antt-appendvec] must be a table")
            star_cfg = pkg_table.get("*", {}) if isinstance(pkg_table, dict) else {}
            if star_cfg and not isinstance(star_cfg, dict):
                raise InvariantParseError(f"{rel_path}: [profile.{name}.package.*] must be a table")

            if isinstance(appendvec_cfg, dict) and "debug-assertions" in appendvec_cfg:
                if not isinstance(appendvec_cfg["debug-assertions"], bool):
                    raise InvariantParseError(
                        f"{rel_path}: [profile.{name}.package.antt-appendvec].debug-assertions must be a bool"
                    )
                eff_app = appendvec_cfg["debug-assertions"]
                eff_app_exp = True
            elif p_app_exp:
                eff_app = p_app
                eff_app_exp = True
            elif isinstance(star_cfg, dict) and "debug-assertions" in star_cfg:
                if not isinstance(star_cfg["debug-assertions"], bool):
                    raise InvariantParseError(
                        f"{rel_path}: [profile.{name}.package.*].debug-assertions must be a bool"
                    )
                eff_app = star_cfg["debug-assertions"]
                eff_app_exp = False
            elif "debug-assertions" in cfg:
                eff_app = eff_dbg
                eff_app_exp = False
            else:
                eff_app = p_app
                eff_app_exp = False

            stack.remove(name)
            resolved[name] = (eff_dbg, eff_ovf, eff_ovf_exp, eff_app, eff_app_exp)
            return resolved[name]

        for prof_name in all_profile_names:
            _dbg, eff_ovf, _ovf_exp, eff_app, _app_exp = resolve_profile(prof_name, set())
            if not eff_ovf:
                errors.append(
                    f"{rel_path}: [profile.{prof_name}] must have effective `overflow-checks = true`"
                )
            if not eff_app:
                errors.append(
                    f"{rel_path}: [profile.{prof_name}] must have effective "
                    f"`package.antt-appendvec.debug-assertions = true`"
                )

    if not found_antt_root:
        errors.append("antt/Cargo.toml not found when checking AnTT Cargo profiles (failing closed)")
    return errors


# ---------------------------------------------------------------------------
# Check 5: Skill symlink and YAML frontmatter integrity
# ---------------------------------------------------------------------------


def _validate_skill_frontmatter(text: str, skill_md_path: str) -> list[str]:
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return [f"{skill_md_path}: missing opening YAML frontmatter delimiter '---'"]
    end_idx = None
    for idx in range(1, len(lines)):
        if lines[idx].strip() == "---":
            end_idx = idx
            break
    if end_idx is None:
        return [f"{skill_md_path}: missing closing YAML frontmatter delimiter '---'"]
    fm_lines = lines[1:end_idx]
    has_name = False
    has_desc = False
    for line in fm_lines:
        m = re.match(r"^([A-Za-z0-9_-]+)\s*:\s*(.*)$", line)
        if not m:
            continue
        key, val = m.group(1), m.group(2).strip()
        if key == "name" and val:
            has_name = True
        elif key == "description" and val:
            has_desc = True
    errs: list[str] = []
    if not has_name:
        errs.append(f"{skill_md_path}: YAML frontmatter missing non-empty 'name:'")
    if not has_desc:
        errs.append(f"{skill_md_path}: YAML frontmatter missing non-empty 'description:'")
    return errs


def check_skills_integrity(repo_root: Path, tree: TreeReader) -> list[str]:
    """Check every symlink/entry in .agents/skills, .claude/skills, and skills/."""
    errors: list[str] = []
    if tree.rev is None:
        for skills_dir in (".agents/skills", ".claude/skills", "skills"):
            dir_path = repo_root / skills_dir
            if not dir_path.exists() and not dir_path.is_symlink():
                continue
            if dir_path.is_symlink() and not dir_path.exists():
                errors.append(f"{skills_dir}: dangling symlink -> {os.readlink(dir_path)}")
                continue
            if not dir_path.is_dir():
                errors.append(f"{skills_dir}: expected directory")
                continue
            for entry in sorted(dir_path.iterdir(), key=lambda p: p.name):
                if entry.name.startswith(".") and not entry.is_symlink():
                    continue
                rel = f"{skills_dir}/{entry.name}"
                if entry.is_symlink():
                    if not entry.exists():
                        errors.append(f"{rel}: dangling skill symlink -> {os.readlink(entry)}")
                        continue
                    if not entry.is_dir():
                        errors.append(f"{rel}: skill symlink target is not a directory -> {os.readlink(entry)}")
                        continue
                elif not entry.is_dir():
                    errors.append(f"{rel}: unexpected non-directory entry in skills directory")
                    continue
                skill_md = entry / "SKILL.md"
                if not skill_md.is_file():
                    errors.append(f"{rel}: missing readable SKILL.md")
                    continue
                try:
                    content = skill_md.read_text(encoding="utf-8")
                except OSError as exc:
                    errors.append(f"{rel}/SKILL.md: unreadable ({exc})")
                    continue
                errors.extend(_validate_skill_frontmatter(content, f"{rel}/SKILL.md"))
        return errors

    # Commit-tree mode (--head <rev>)
    index = tree._ensure_tree_index()
    skill_roots: set[str] = set()
    for p, (mode, _sha) in index.items():
        for prefix in (".agents/skills/", ".claude/skills/", "skills/"):
            if p.startswith(prefix):
                rest = p[len(prefix) :]
                entry_name = rest.split("/", 1)[0]
                entry_rel = f"{prefix}{entry_name}"
                if "/" not in rest and mode == "120000":
                    # Symlink to a skill directory inside git tree
                    target = tree.read_text(entry_rel, follow_symlinks=False)
                    assert target is not None
                    if target.startswith("/"):
                        errors.append(f"{entry_rel}: absolute skill symlink '{target}'")
                        continue
                    resolved = posixpath.normpath(posixpath.join(posixpath.dirname(entry_rel), target))
                    skill_md_path = f"{resolved}/SKILL.md"
                    content = tree.read_text(skill_md_path, follow_symlinks=True)
                    if content is None:
                        errors.append(f"{entry_rel}: dangling skill symlink or missing SKILL.md at {skill_md_path}")
                    else:
                        errors.extend(_validate_skill_frontmatter(content, f"{entry_rel}/SKILL.md"))
                else:
                    skill_roots.add(entry_rel)
    for entry_rel in sorted(skill_roots):
        skill_md_path = f"{entry_rel}/SKILL.md"
        content = tree.read_text(skill_md_path, follow_symlinks=True)
        if content is None:
            errors.append(f"{entry_rel}: missing SKILL.md")
        else:
            errors.extend(_validate_skill_frontmatter(content, skill_md_path))
    return errors


# ---------------------------------------------------------------------------
# Main orchestrator
# ---------------------------------------------------------------------------


@dataclass
class CheckResult:
    errors: list[str] = field(default_factory=list)
    allowlist_additions: list[AllowlistEntry] = field(default_factory=list)
    allowlist_used: list[tuple[str, str]] = field(default_factory=list)


def run_repo_checks(
    repo_root: Path,
    *,
    base_ref: str | None = None,
    head_ref: str | None = None,
    check_profiles: bool = True,
    check_skills: bool = True,
    check_whole_tree_builds: bool = True,
) -> CheckResult:
    base_sha = resolve_merge_base(repo_root, base_ref, head_ref)
    base_tree = TreeReader(repo_root=repo_root, rev=base_sha)
    head_tree = TreeReader(repo_root=repo_root, rev=head_ref)
    try:
        return _run_repo_checks_with_trees(
            repo_root,
            base_sha,
            head_ref,
            base_tree,
            head_tree,
            check_profiles=check_profiles,
            check_skills=check_skills,
            check_whole_tree_builds=check_whole_tree_builds,
        )
    finally:
        base_tree.close()
        head_tree.close()


def _run_repo_checks_with_trees(
    repo_root: Path,
    base_sha: str,
    head_ref: str | None,
    base_tree: TreeReader,
    head_tree: TreeReader,
    *,
    check_profiles: bool,
    check_skills: bool,
    check_whole_tree_builds: bool,
) -> CheckResult:
    result = CheckResult()

    # 0. Load and validate allowlist (and report any newly added entries vs merge base)
    base_allowlist = parse_allowlist(base_tree.read_text(ALLOWLIST_REL_PATH))
    head_allowlist = parse_allowlist(head_tree.read_text(ALLOWLIST_REL_PATH))
    base_allow_keys = {(e.kind, e.key) for e in base_allowlist}
    head_allow_keys = {(e.kind, e.key) for e in head_allowlist}
    for entry in head_allowlist:
        if (entry.kind, entry.key) not in base_allow_keys:
            result.allowlist_additions.append(entry)

    def is_allowed(kind: str, key: str) -> bool:
        if (kind, key) in head_allow_keys:
            result.allowlist_used.append((kind, key))
            return True
        return False

    diff_entries = collect_diff(repo_root, base_sha, head_ref)

    def _net_added_locations(
        before_by_path: Counter[tuple[str, Any]],
        after_locs_by_key: dict[Any, list[tuple[str, int]]],
        rename_old_to_new: dict[str, str],
    ) -> list[tuple[Any, str, int]]:
        """Compute genuinely added (key, path, line) occurrences, allowing same-file retention and cross-file moves."""
        # First cancel occurrences retained at the same (or renamed) path.
        remaining_before: Counter[Any] = Counter()
        retained_budget: Counter[tuple[str, Any]] = Counter()
        for (old_p, k), cnt in before_by_path.items():
            mapped = rename_old_to_new.get(old_p, old_p)
            retained_budget[(mapped, k)] += cnt

        unmatched_after: dict[Any, list[tuple[str, int]]] = {}
        for k, locs in after_locs_by_key.items():
            for new_p, lineno in locs:
                if retained_budget[(new_p, k)] > 0:
                    retained_budget[(new_p, k)] -= 1
                else:
                    unmatched_after.setdefault(k, []).append((new_p, lineno))

        # Any leftover budget from removed/moved-out occurrences cancels cross-file moves.
        for (_p, k), cnt in retained_budget.items():
            if cnt > 0:
                remaining_before[k] += cnt

        added: list[tuple[Any, str, int]] = []
        for k, locs in sorted(unmatched_after.items(), key=lambda kv: str(kv[0])):
            credit = remaining_before[k]
            for new_p, lineno in locs[credit:]:
                added.append((k, new_p, lineno))
        return added

    rename_old_to_new = {
        d.old_path: d.new_path
        for d in diff_entries
        if d.old_path is not None and d.new_path is not None and d.status in ("R", "C")
    }

    # 1a. AnTT axioms in .antt files (moves across files allowed via multiset comparison)
    before_axioms_by_path: Counter[tuple[str, tuple[str, tuple[str, ...]]]] = Counter()
    after_axiom_locs: dict[tuple[str, tuple[str, ...]], list[tuple[str, int]]] = {}

    touched_antt_old: set[str] = set()
    touched_antt_new: set[str] = set()
    for d in diff_entries:
        if d.old_path and is_in_antt_axiom_scope(d.old_path):
            touched_antt_old.add(d.old_path)
        if d.new_path and is_in_antt_axiom_scope(d.new_path):
            touched_antt_new.add(d.new_path)

    for old_p in sorted(touched_antt_old):
        src = base_tree.read_text(old_p)
        if src is not None:
            for ax in extract_antt_axioms(src, old_p):
                before_axioms_by_path[(old_p, (ax.name, ax.signature))] += 1

    for new_p in sorted(touched_antt_new):
        src = head_tree.read_text(new_p)
        if src is not None:
            for ax in extract_antt_axioms(src, new_p):
                after_axiom_locs.setdefault((ax.name, ax.signature), []).append((new_p, ax.line))

    for sig_key, new_p, lineno in _net_added_locations(before_axioms_by_path, after_axiom_locs, rename_old_to_new):
        name = sig_key[0]
        allow_key = f"{new_p}:{name}"
        if not is_allowed("antt-axiom", allow_key):
            result.errors.append(f"{new_p}:{lineno}: added AnTT `axiom {name}`")

    # 1b. antt-project.json `"axioms"` additions (moves across projects allowed via multiset)
    before_proj_by_path: Counter[tuple[str, str]] = Counter()
    after_proj_locs: dict[str, list[tuple[str, int]]] = {}

    touched_proj_old: set[str] = set()
    touched_proj_new: set[str] = set()
    for d in diff_entries:
        if d.old_path and is_in_antt_project_scope(d.old_path):
            touched_proj_old.add(d.old_path)
        if d.new_path and is_in_antt_project_scope(d.new_path):
            touched_proj_new.add(d.new_path)

    for old_p in sorted(touched_proj_old):
        src = base_tree.read_text(old_p)
        if src is not None:
            for ax in extract_antt_project_axioms(src, old_p):
                before_proj_by_path[(old_p, ax)] += 1

    for new_p in sorted(touched_proj_new):
        src = head_tree.read_text(new_p)
        if src is not None:
            for ax in extract_antt_project_axioms(src, new_p):
                after_proj_locs.setdefault(ax, []).append((new_p, 0))

    for ax, new_p, _lineno in _net_added_locations(before_proj_by_path, after_proj_locs, rename_old_to_new):
        allow_key = f"{new_p}:{ax}"
        if not is_allowed("antt-project-axiom", allow_key):
            result.errors.append(f"{new_p}: added antt-project.json axiom `{ax}`")

    # 2a. Rust dialect (#![dialect(Rust)]) and newly added src/**/*.rs files in Rattle crates
    for d in diff_entries:
        if d.new_path is None or not is_in_dialect_scope(d.new_path):
            continue
        new_p = d.new_path
        # Only trust old_path if it was ALSO in dialect scope (prevents `git mv` out of exempt dirs!).
        old_in_scope = d.old_path if (d.old_path is not None and is_in_dialect_scope(d.old_path)) else None

        # New .rs source file inside a Rattle crate (`src/**/*.rs`); renaming an existing in-scope crate src .rs file is allowed.
        is_crate_rs = new_p.endswith(".rs") and "src" in new_p.split("/")[:-1]
        old_is_crate_rs = (
            old_in_scope is not None
            and old_in_scope.endswith(".rs")
            and "src" in old_in_scope.split("/")[:-1]
        )
        if is_crate_rs and not old_is_crate_rs:
            if not is_allowed("rust-source", new_p):
                result.errors.append(
                    f"{new_p}: added new `.rs` source file in a Rattle crate (implicitly enables Rust dialect; use `.rt`)"
                )

        new_src = head_tree.read_text(new_p, follow_symlinks=True)
        if new_src is None:
            continue
        new_analysis = analyze_rattle_source(new_src, new_p, check_foreign=False)
        old_has_dialect = False
        if old_in_scope is not None:
            if old_in_scope.endswith(".rs"):
                # A legacy `.rs` file was already in Dialect::Rust; renaming `.rs` -> `.rt` with `#![dialect(Rust)]` preserves it.
                old_has_dialect = True
            else:
                old_src = base_tree.read_text(old_in_scope, follow_symlinks=True)
                if old_src is not None:
                    old_analysis = analyze_rattle_source(old_src, old_in_scope, check_foreign=False)
                    old_has_dialect = old_analysis.has_rust_dialect
        if new_analysis.has_rust_dialect and not old_has_dialect:
            if not is_allowed("rust-dialect", new_p):
                line_info = f":{new_analysis.dialect_lines[0]}" if new_analysis.dialect_lines else ""
                result.errors.append(f"{new_p}{line_info}: added `#![dialect(Rust)]`")

    # 2b. Shipped Rattle foreign extern "Rust"/"C" items & #[opaque_pointer]
    before_foreign_by_path: Counter[tuple[str, ForeignItem]] = Counter()
    after_foreign_locs: dict[ForeignItem, list[tuple[str, int]]] = {}
    before_forbidden_attrs: Counter[tuple[str, str]] = Counter()
    after_forbidden_attrs: Counter[tuple[str, str]] = Counter()
    after_attr_locs: dict[tuple[str, str], list[int]] = {}

    touched_rattle_old: set[str] = set()
    touched_rattle_new: set[str] = set()
    for d in diff_entries:
        if d.old_path and is_in_shipped_rattle_scope(d.old_path):
            touched_rattle_old.add(d.old_path)
        if d.new_path and is_in_shipped_rattle_scope(d.new_path):
            touched_rattle_new.add(d.new_path)

    for old_p in sorted(touched_rattle_old):
        src = base_tree.read_text(old_p, follow_symlinks=True)
        if src is not None:
            analysis = analyze_rattle_source(src, old_p, check_foreign=True)
            for item, _line in analysis.foreign_items:
                before_foreign_by_path[(old_p, item)] += 1
            for _line in analysis.standalone_opaque_pointer_lines:
                before_forbidden_attrs[(old_p, "opaque_pointer")] += 1

    for new_p in sorted(touched_rattle_new):
        src = head_tree.read_text(new_p, follow_symlinks=True)
        if src is not None:
            analysis = analyze_rattle_source(src, new_p, check_foreign=True)
            for item, lineno in analysis.foreign_items:
                after_foreign_locs.setdefault(item, []).append((new_p, lineno))
            for lineno in analysis.standalone_opaque_pointer_lines:
                after_forbidden_attrs[(new_p, "opaque_pointer")] += 1
                after_attr_locs.setdefault((new_p, "opaque_pointer"), []).append(lineno)

    for item, new_p, lineno in _net_added_locations(before_foreign_by_path, after_foreign_locs, rename_old_to_new):
        allow_kind = item.allowlist_kind()
        allow_key = f"{new_p}:{item.allowlist_subkey()}"
        if not is_allowed(allow_kind, allow_key):
            op_note = " with #[opaque_pointer]" if item.opaque_pointer else ""
            result.errors.append(f"{new_p}:{lineno}: added extern \"{item.abi}\" {item.kind} `{item.name}`{op_note}")

    for (new_p, attr_name), after_count in sorted(after_forbidden_attrs.items()):
        net_added = after_count - before_forbidden_attrs[(new_p, attr_name)]
        if net_added > 0:
            for lineno in after_attr_locs[(new_p, attr_name)][:net_added]:
                allow_key = f"{new_p}:{attr_name}"
                if not is_allowed("rattle-attr", allow_key):
                    result.errors.append(f"{new_p}:{lineno}: added foreign/proof-affecting attribute `#[{attr_name}]`")

    # 3. Shipped BUILD.bazel files (diff-based ratchet + whole-tree parse/eval sanity;
    #    if any .bzl file changed, compare ALL shipped BUILD.bazel files against merge base)
    base_bzl_cache: dict[str, dict[str, Any]] = {}
    head_bzl_cache: dict[str, dict[str, Any]] = {}
    any_bzl_changed = any(
        (d.old_path is not None and d.old_path.endswith(".bzl"))
        or (d.new_path is not None and d.new_path.endswith(".bzl"))
        for d in diff_entries
    )

    def _compare_build_targets(new_p: str, old_p: str | None) -> None:
        new_targets = parse_build_bazel(head_tree, new_p, head_bzl_cache)
        old_targets = (
            parse_build_bazel(base_tree, old_p, base_bzl_cache)
            if (old_p is not None and is_in_shipped_build_scope(old_p))
            else {}
        )

        for target_name, new_t in sorted(new_targets.items()):
            old_t = old_targets.get(target_name)
            old_unproved = set(old_t.unproved) if old_t else set()
            old_unproved_tests = set(old_t.unproved_tests) if old_t else set()
            old_axioms = set(old_t.axioms) if old_t else set()
            old_proved = old_t.proved if old_t else True
            old_proves_on_build = old_t.proves_on_build if old_t else True
            old_provable_rule = old_t.is_provable_rule if old_t else False
            old_rattle_join = old_t.is_rattle_join if old_t else False

            for mod in sorted(set(new_t.unproved) - old_unproved):
                key = f"{new_p}:{target_name}:{mod}"
                if not is_allowed("build-unproved", key):
                    result.errors.append(f"{new_p}:{new_t.line}: target `{target_name}` added `unproved` module `{mod}`")

            for mod in sorted(set(new_t.unproved_tests) - old_unproved_tests):
                key = f"{new_p}:{target_name}:{mod}"
                if not is_allowed("build-unproved-test", key):
                    result.errors.append(
                        f"{new_p}:{new_t.line}: target `{target_name}` added `unproved_tests` module `{mod}`"
                    )

            for ax in sorted(set(new_t.axioms) - old_axioms):
                key = f"{new_p}:{target_name}:{ax}"
                if not is_allowed("build-axiom", key):
                    result.errors.append(f"{new_p}:{new_t.line}: target `{target_name}` added `axioms` entry `{ax}`")

            if not new_t.proved and old_proved:
                key = f"{new_p}:{target_name}"
                if not is_allowed("build-proved-false", key):
                    result.errors.append(f"{new_p}:{new_t.line}: target `{target_name}` set `proved = False`")

            if not new_t.proves_on_build and old_proves_on_build:
                key = f"{new_p}:{target_name}"
                if not is_allowed("build-proves-on-build-false", key):
                    result.errors.append(f"{new_p}:{new_t.line}: target `{target_name}` set `proves_on_build = False`")

            if new_t.is_provable_rule and not old_provable_rule:
                key = f"{new_p}:{target_name}"
                if not is_allowed("build-provable-rule", key):
                    result.errors.append(
                        f"{new_p}:{new_t.line}: target `{target_name}` uses `{new_t.rule_kind}` (declares unproved default target)"
                    )

            if new_t.is_rattle_join and not old_rattle_join:
                key = f"{new_p}:{target_name}"
                if not is_allowed("build-rattle-join", key):
                    result.errors.append(f"{new_p}:{new_t.line}: target `{target_name}` uses `{new_t.rule_kind}` (unproved)")

    checked_head_builds: set[str] = set()
    for d in diff_entries:
        if d.new_path is None or not is_in_shipped_build_scope(d.new_path):
            continue
        checked_head_builds.add(d.new_path)
        _compare_build_targets(d.new_path, d.old_path)

    if check_whole_tree_builds:
        for rel_p in head_tree.list_files(prefixes=SHIPPED_BUILD_ROOTS):
            if rel_p in checked_head_builds or not is_in_shipped_build_scope(rel_p):
                continue
            if any_bzl_changed:
                _compare_build_targets(rel_p, rel_p)
            else:
                parse_build_bazel(head_tree, rel_p, head_bzl_cache)

    # 4. AnTT Cargo profiles
    if check_profiles:
        extra_cargo = {
            d.new_path
            for d in diff_entries
            if d.new_path is not None and posixpath.basename(d.new_path) == "Cargo.toml"
        }
        result.errors.extend(check_antt_cargo_profiles(head_tree, extra_cargo_paths=extra_cargo))

    # 5. Skill symlink and frontmatter integrity
    if check_skills:
        result.errors.extend(check_skills_integrity(repo_root, head_tree))

    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Check fail-closed Rattle & AnTT repository invariants.")
    parser.add_argument("--base", default=None, help="Explicit base ref/commit for merge-base resolution.")
    parser.add_argument("--head", default=None, help="Check a committed ref instead of the working tree.")
    parser.add_argument("--repo-root", default=None, help="Repository root (defaults to git toplevel).")
    parser.add_argument("--self-test", action="store_true", help="Run the self-test suite only.")
    parser.add_argument(
        "--with-self-test",
        action="store_true",
        help="Run repository invariant checks and then the self-test suite.",
    )
    args = parser.parse_args(argv)

    start = time.monotonic()

    if args.self_test:
        from test_check_invariants import run_self_tests

        return run_self_tests()

    repo_root = (
        Path(args.repo_root).resolve()
        if args.repo_root
        else Path(run_git(Path.cwd(), ["rev-parse", "--show-toplevel"]).stdout.decode("utf-8").strip())
    )

    try:
        res = run_repo_checks(repo_root, base_ref=args.base, head_ref=args.head)
    except InvariantParseError as exc:
        print(f"error: [invariants] {exc}", file=sys.stderr)
        return 1

    for entry in res.allowlist_additions:
        print(f"[invariants] ALLOWLIST ADDITION ({ALLOWLIST_REL_PATH}): {entry.raw_line}")
    for kind, key in sorted(set(res.allowlist_used)):
        print(f"[invariants] allowed via {ALLOWLIST_REL_PATH}: {kind} {key}")

    if res.errors:
        print(f"error: [invariants] {len(res.errors)} invariant violation(s) found:", file=sys.stderr)
        for err in res.errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    elapsed = time.monotonic() - start
    print(f"[invariants] OK ({elapsed:.2f}s)")

    if args.with_self_test:
        from test_check_invariants import run_self_tests

        return run_self_tests()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
