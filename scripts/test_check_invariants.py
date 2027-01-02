#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Self-test suite for scripts/check_invariants.py (fast, deterministic, fail-closed)."""

from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from typing import Callable

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import check_invariants as ci  # noqa: E402


BASE_ANTT_CARGO_TOML = """\
[workspace]
members = ["crates/*"]

[profile.dev]
opt-level = 1
debug = 0

[profile.release]
lto = "fat"
codegen-units = 1
overflow-checks = true

[profile.release.package.antt-appendvec]
debug-assertions = true
"""

BASE_BOOTSTRAP_CARGO_TOML = """\
[package]
name = "antt-facade"
edition = "2024"

[dependencies]
antt-elab = { path = "antt/crates/antt-elab" }

[profile.release]
overflow-checks = true
package.antt-appendvec.debug-assertions = true
"""

VALID_SKILL_MD = """\
---
name: sample
description: Sample skill for self-test.
---
# Sample
"""


class MiniRepo:
    """Helper to build a minimal git repo fixture in a temporary directory."""

    _template_root: Path | None = None

    @classmethod
    def set_template(cls, template_root: Path | None) -> None:
        cls._template_root = template_root

    def __init__(self, root: Path, *, with_main_branch: bool = True) -> None:
        self.root = root
        if with_main_branch and self._template_root is not None:
            shutil.copytree(self._template_root, self.root, symlinks=True)
            return
        self.root.mkdir(parents=True, exist_ok=True)
        self._git("init", "-b", "main" if with_main_branch else "unmatched")
        self._git("config", "user.email", "test@example.com")
        self._git("config", "user.name", "Test")
        self._git("config", "commit.gpgsign", "false")
        self.write("antt/Cargo.toml", BASE_ANTT_CARGO_TOML)
        self.write("rattle/bootstrap/image/Cargo.toml", BASE_BOOTSTRAP_CARGO_TOML)
        self.write("skills/sample/SKILL.md", VALID_SKILL_MD)
        self.symlink(".agents/skills/sample", "../../skills/sample")
        self.symlink(".claude/skills/sample", "../../skills/sample")
        self.write("scripts/invariants-allowlist.txt", "# Allowlist\n")
        self.write("rattle/library/core/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = ["mem-unproved"])\n')
        self.write("rattle/library/core/src/lib.rt", "pub fn ok() -> u32 { 1 }\n")
        self.write("rattle/compiler/legacy/src/lib.rt", "#![dialect(Rust)]\npub fn legacy() {}\n")
        self.write("rattle/compiler/legacy/src/old.rs", "pub fn legacy_rs() {}\n")
        self.write("rattle/tests/errors/dialect/fixture.rs", "fn fix() {}\n")
        self.write("rattle/tests/dialect/exempt/src/x.rt", "#![dialect(Rust)]\npub fn d() {}\n")
        self.write("rattle/compiler/antt-facade/src/rust_only.rs", "pub fn f() {}\n")
        self.write(
            "rattle/compiler/antt/src/facade.rt",
            '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub type Path;\n    pub safe fn existing();\n}\n',
        )
        self.write("rattle/logic/demo/src/Old.antt", "axiom pub existing_ax : ℕ\n")
        self.write("rattle/logic/demo/antt-project.json", '{"name": "demo", "axioms": ["demo.Old.existing_ax"]}\n')
        self.write("rattle/tools/tracer/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_binary")\nrattle_binary(name = "tracer", deps = [])\n')
        self.write("rattle/bazel/consts.bzl", 'CORE_UNPROVED = ["mem-unproved"]\n')
        self.commit("base")
        if with_main_branch:
            self._git("checkout", "-b", "feature")

    def _git(self, *args: str) -> None:
        env = dict(os.environ)
        env["GIT_CONFIG_GLOBAL"] = "/dev/null"
        env["GIT_CONFIG_NOSYSTEM"] = "1"
        proc = subprocess.run(
            ["git", *args],
            cwd=str(self.root),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if proc.returncode != 0:
            raise RuntimeError(f"git {' '.join(args)} failed: {proc.stderr.decode()}")

    def write(self, rel: str, content: str) -> None:
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content, encoding="utf-8")

    def remove(self, rel: str) -> None:
        p = self.root / rel
        if p.is_symlink() or p.is_file():
            p.unlink()
        elif p.is_dir():
            shutil.rmtree(p)

    def symlink(self, rel: str, target: str) -> None:
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        if p.is_symlink() or p.exists():
            p.unlink()
        os.symlink(target, p)

    def mv(self, src: str, dst: str) -> None:
        (self.root / dst).parent.mkdir(parents=True, exist_ok=True)
        self._git("mv", src, dst)

    def commit(self, msg: str) -> None:
        self._git("add", "-A")
        self._git("commit", "-m", msg, "--quiet")

    def check(self, *, base_ref: str | None = None) -> ci.CheckResult:
        return ci.run_repo_checks(self.root, base_ref=base_ref)


def _expect_fail(fn: Callable[[], ci.CheckResult], expected_substr: str) -> None:
    try:
        res = fn()
    except ci.InvariantParseError as exc:
        msg = str(exc)
        if expected_substr not in msg:
            raise AssertionError(f"expected error containing {expected_substr!r}, got parse error: {msg!r}")
        return
    if not res.errors:
        raise AssertionError(f"expected failure containing {expected_substr!r}, but check PASSED")
    joined = "\n".join(res.errors)
    if expected_substr not in joined:
        raise AssertionError(f"expected failure containing {expected_substr!r}, got:\n{joined}")


def _expect_pass(fn: Callable[[], ci.CheckResult]) -> ci.CheckResult:
    res = fn()
    if res.errors:
        raise AssertionError("expected PASS, got errors:\n" + "\n".join(f"  - {e}" for e in res.errors))
    return res


def test_clean_baseline_passes(tmp: Path) -> None:
    repo = MiniRepo(tmp)
    _expect_pass(repo.check)


def test_unresolved_merge_base_fails_closed(tmp: Path) -> None:
    repo = MiniRepo(tmp, with_main_branch=False)
    old_env = {k: os.environ.pop(k, None) for k in ("QUEST_BASE", "QUEST_LAND_BASE")}
    try:
        _expect_fail(repo.check, "cannot resolve merge base")
    finally:
        for k, v in old_env.items():
            if v is not None:
                os.environ[k] = v


def test_antt_axioms_negative_and_positive(tmp: Path) -> None:
    # 1. Plain added axiom refused
    r1 = MiniRepo(tmp / "plain")
    r1.write("rattle/logic/demo/src/New.antt", "axiom bad : ℕ\n")
    _expect_fail(r1.check, "added AnTT `axiom bad`")

    # 2. Indented axiom pub inside mod block refused
    r2 = MiniRepo(tmp / "mod")
    r2.write("antt/lib/src/Foo.antt", "mod M where\n  axiom pub secret {ℓ} : Type ℓ\n")
    _expect_fail(r2.check, "added AnTT `axiom secret`")

    # 3. Axiom hidden after comment/string/byte-literal refused
    r3 = MiniRepo(tmp / "after_tricks")
    r3.write(
        "rattle/library/core/specs/Tricks.antt",
        's1 = "--"\ns2 = "{-"\nc = b\'"\'\n{- comment -} axiom sneaky : ℕ\n',
    )
    _expect_fail(r3.check, "added AnTT `axiom sneaky`")

    # 4. Unclosed block comment and unclosed string fail closed
    r4 = MiniRepo(tmp / "unclosed_comment")
    r4.write("rattle/logic/demo/src/Bad.antt", "{- unclosed comment\n")
    _expect_fail(r4.check, "unclosed AnTT block comment")

    r5 = MiniRepo(tmp / "unclosed_str")
    r5.write("rattle/logic/demo/src/BadStr.antt", 'x = "unclosed\n')
    _expect_fail(r5.check, "unclosed AnTT string literal")

    # 5. Strengthening/changing an existing axiom's type is refused
    r6 = MiniRepo(tmp / "mutated")
    r6.write("rattle/logic/demo/src/Old.antt", "axiom pub existing_ax : ⊥\n")
    _expect_fail(r6.check, "added AnTT `axiom existing_ax`")

    # 6. Added axiom in antt-project.json refused, invalid JSON fails closed
    r7 = MiniRepo(tmp / "proj_axiom")
    r7.write("rattle/logic/demo/antt-project.json", '{"name": "demo", "axioms": ["demo.Old.existing_ax", "Prim.Axiom.lem"]}\n')
    _expect_fail(r7.check, "added antt-project.json axiom `Prim.Axiom.lem`")

    r8 = MiniRepo(tmp / "proj_bad_json")
    r8.write("rattle/logic/demo/antt-project.json", "{ not valid json")
    _expect_fail(r8.check, "invalid JSON")

    # 8. Duplicate axiom in a new file attributes the error to the NEW file (not the existing file)
    r9 = MiniRepo(tmp / "dup_ax")
    r9.write("rattle/logic/demo/src/Old.antt", "-- edited\naxiom pub existing_ax : ℕ\n")
    r9.write("rattle/logic/demo/src/Copy.antt", "axiom pub existing_ax : ℕ\n")
    _expect_fail(r9.check, "rattle/logic/demo/src/Copy.antt:1: added AnTT `axiom existing_ax`")

    # 9. Axiom added in rattle/third_party/** (symlink target for rattle/logic) is refused
    r10 = MiniRepo(tmp / "third_party_antt")
    r10.write("rattle/third_party/iris/logic/src/Bad.antt", "axiom tp_bad : ⊥\n")
    _expect_fail(r10.check, "added AnTT `axiom tp_bad`")

    # 7. Positive cases: comments, nested block comments, strings, «axiom», M.axiom, r.axiom, tests/, move, removal
    rp = MiniRepo(tmp / "pos")
    rp.write(
        "rattle/logic/demo/src/Clean.antt",
        """\
-- axiom in_line_comment : ⊥
{- outer {- inner -} axiom in_block_comment : ⊥ -}
s = "axiom in_string : ⊥ \\" axiom still_string"
«axiom» : ℕ
«axiom» = 0
x = Foo.axiom
y = r.axiom
my_axiom : ℕ
my_axiom = 1
""",
    )
    # Move existing axiom across files with different indentation
    rp.write("rattle/logic/demo/src/Old.antt", "-- moved out\n")
    rp.write("rattle/logic/demo/src/Moved.antt", "mod Inner where\n  axiom pub existing_ax : ℕ\n")
    # Adding axiom inside */tests/** is allowed
    rp.write("rattle/compiler/foo/tests/AxiomTest.antt", "axiom test_only : ⊥\n")
    _expect_pass(rp.check)


def test_rattle_dialect_rs_extern_and_attrs(tmp: Path) -> None:
    # 1. Added #![dialect(Rust)] refused (including obfuscated spacing/comments and cfg_attr)
    r1 = MiniRepo(tmp / "dialect")
    r1.write("rattle/library/core/src/new.rt", "# ! [ /* c */ dialect ( Rust ) ]\npub fn f() {}\n")
    _expect_fail(r1.check, "added `#![dialect(Rust)]`")

    r2 = MiniRepo(tmp / "cfg_attr_dialect")
    r2.write("rattle/library/core/src/new.rt", "#[cfg_attr(all(), dialect(Rust))]\npub fn f() {}\n")
    _expect_fail(r2.check, "added `#![dialect(Rust)]`")

    # 2. Symlinked source under third_party / reference/tests / bazel/harness adding #![dialect(Rust)] refused
    r3 = MiniRepo(tmp / "symlink_dialect")
    r3.write("rattle/third_party/ext/src/bad.rt", "#![dialect(Rust)]\npub fn bad() {}\n")
    r3.symlink("rattle/bazel/harness/linked.rt", "../../third_party/ext/src/bad.rt")
    _expect_fail(r3.check, "added `#![dialect(Rust)]`")

    # 3. New .rs file under rattle/library/core/src/ refused
    r4 = MiniRepo(tmp / "new_rs")
    r4.write("rattle/library/core/src/bad.rs", "pub fn bad() {}\n")
    _expect_fail(r4.check, "added new `.rs` source file")

    # 4. Added extern "Rust" fn / type, extern "C" fn, #[opaque_pointer], and #[unproved] refused
    r5 = MiniRepo(tmp / "extern_rust_fn")
    r5.write(
        "rattle/compiler/antt/src/facade.rt",
        '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub type Path;\n    pub safe fn existing();\n    pub safe fn added_fn();\n}\n',
    )
    _expect_fail(r5.check, 'added extern "Rust" fn `added_fn`')

    r6 = MiniRepo(tmp / "extern_rust_opaque")
    r6.write(
        "rattle/compiler/antt/src/facade.rt",
        '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub type Path;\n    #[opaque_pointer]\n    pub safe fn existing();\n}\n',
    )
    _expect_fail(r6.check, "with #[opaque_pointer]")

    r7 = MiniRepo(tmp / "extern_c")
    r7.write("rattle/library/core/src/c_ffi.rt", 'unsafe extern "C" { fn strlen(p: *const u8) -> usize; }\n')
    _expect_fail(r7.check, 'added extern "C" fn `strlen`')

    r7b = MiniRepo(tmp / "extern_bare")
    r7b.write("rattle/library/core/src/bare_ffi.rt", "extern { fn bare_c(); }\n")
    _expect_fail(r7b.check, 'added extern "C" fn `bare_c`')

    r8 = MiniRepo(tmp / "opaque_attr")
    r8.write("rattle/library/core/src/skip.rt", "#[opaque_pointer]\npub fn skip() {}\n")
    _expect_fail(r8.check, "attribute `#[opaque_pointer]`")

    # 4b. Moving a dialect or .rs file OUT of an exempt dir into shipped code is refused
    r_mv1 = MiniRepo(tmp / "mv_from_dialect")
    r_mv1.mv("rattle/tests/dialect/exempt/src/x.rt", "rattle/library/core/src/x.rt")
    _expect_fail(r_mv1.check, "added `#![dialect(Rust)]`")

    r_mv2 = MiniRepo(tmp / "mv_from_facade")
    r_mv2.mv("rattle/compiler/antt-facade/src/rust_only.rs", "rattle/compiler/lower/src/rust_only.rs")
    _expect_fail(r_mv2.check, "added new `.rs` source file")

    r_mv3 = MiniRepo(tmp / "mv_fixture_into_src")
    r_mv3.mv("rattle/tests/errors/dialect/fixture.rs", "rattle/library/core/src/fixture.rs")
    _expect_fail(r_mv3.check, "added new `.rs` source file")

    # 5. Unclosed /* comment or raw string fails closed
    r9 = MiniRepo(tmp / "unclosed_c")
    r9.write("rattle/library/core/src/bad.rt", "/* unclosed")
    _expect_fail(r9.check, "unclosed block comment")

    # 6. Positive: git mv existing legacy dialect, renaming legacy .rs -> .rt keeping dialect,
    #    non-src .rs test fixture, strings/comments mentioning dialect/extern,
    #    rattle/tests/dialect/, genuine Rust crate antt-facade, extern "Rattle", extern "C" fn, moving extern "Rust" item
    rp = MiniRepo(tmp / "pos")
    rp.mv("rattle/compiler/legacy/src/lib.rt", "rattle/compiler/legacy/src/moved.rt")
    rp.mv("rattle/compiler/legacy/src/old.rs", "rattle/compiler/legacy/src/old.rt")
    rp.write("rattle/compiler/legacy/src/old.rt", "#![dialect(Rust)]\npub fn legacy_rs() {}\n")
    rp.write("rattle/tests/errors/dialect/new_case.rs", "fn fixture() {}\n")
    rp.write(
        "rattle/library/core/src/strings.rt",
        'const MSG: &str = "#![dialect(Rust)] extern \\"Rust\\" { fn fake(); }";\n'
        'const RAW: &str = r#"#![dialect(Rust)]"#;\n'
        '// #![dialect(Rust)]\n'
        '/* /* nested */ #![dialect(Rust)] */\n'
        'unsafe extern "Rattle" { fn internal_linked(); }\n'
        'pub extern "C" fn callback() {}\n',
    )
    rp.write("rattle/tests/dialect/sample/src/main.rs", "#![dialect(Rust)]\nfn main() {}\n")
    rp.write("rattle/compiler/antt-facade/src/extra.rs", "pub fn ok() {}\n")
    # Move existing extern "Rust" fn to another file
    rp.write(
        "rattle/compiler/antt/src/facade.rt",
        '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub type Path;\n}\n',
    )
    rp.write(
        "rattle/compiler/antt/src/facade_extra.rt",
        '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub safe fn existing();\n}\n',
    )
    _expect_pass(rp.check)


def test_build_bazel_starlark_evaluator(tmp: Path) -> None:
    # 1. Added unproved, unproved_tests, axioms, proved=False, proves_on_build=False, provable_library, rattle_join
    cases = [
        ("unproved", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = ["mem-unproved", "new-mod"])\n', "added `unproved` module `new-mod`"),
        ("unproved_tests", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = ["mem-unproved"], unproved_tests = ["t-mod"])\n', "added `unproved_tests` module `t-mod`"),
        ("axioms", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = ["mem-unproved"], axioms = ["Prim.Axiom.lem"])\n', "added `axioms` entry `Prim.Axiom.lem`"),
        ("proved_false", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", proved = False)\n', "set `proved = False`"),
        ("proves_on_build", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", proves_on_build = False)\n', "set `proves_on_build = False`"),
        ("provable_lib", 'load("//bazel:safety.bzl", "provable_library")\nprovable_library(name = "core")\n', "uses `provable_library`"),
        ("rattle_join", 'load("//bazel:rules.bzl", "rattle_join")\nrattle_join(name = "joined", crate = ":core", image = ":img")\n', "uses `rattle_join`"),
        ("program_test_unproved", 'load("//tests:defs.bzl", "program_test")\nprogram_test(name = "core", proved = False)\n', "set `proved = False`"),
        ("joined_test", 'load("//tests:defs.bzl", "joined_test")\njoined_test(name = "core", crate = ":c", image = ":i")\n', "uses `joined_test`"),
        ("var_comp", 'load("//bazel:rules.bzl", "rattle_library")\nMODS = ["mem-unproved", "sneaky"]\nrattle_library(name = "core", unproved = [m for m in MODS])\n', "added `unproved` module `sneaky`"),
        ("kwargs_dict", 'load("//bazel:rules.bzl", "rattle_library")\nOPTS = {"proved": False}\nrattle_library(name = "core", **OPTS)\n', "set `proved = False`"),
        ("target_comp", 'load("//bazel:rules.bzl", "rattle_library")\n[rattle_library(name = n, proved = False) for n in ["core"]]\n', "set `proved = False`"),
        ("aliased_load", 'load("//bazel:rules.bzl", sneaky = "rattle_library")\nsneaky(name = "core", proved = False)\n', "set `proved = False`"),
        ("unknown_macro", 'load("//custom:sneaky.bzl", "my_lib")\nmy_lib(name = "core")\n', "unknown/untracked macro 'my_lib'"),
        ("select_attr", 'load("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = select({"//conditions:default": ["x"]}))\n', "cannot statically evaluate"),
        ("syntax_err", 'rattle_library(name = "core"\n', "unparsable BUILD.bazel"),
    ]
    for label, content, expected in cases:
        r = MiniRepo(tmp / label)
        r.write("rattle/library/core/BUILD.bazel", content)
        _expect_fail(r.check, expected)

    # 2. Shipped tools/ target adding proved = False is refused
    rt = MiniRepo(tmp / "tools_proved_false")
    rt.write("rattle/tools/tracer/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_binary")\nrattle_binary(name = "tracer", proved = False, deps = [])\n')
    _expect_fail(rt.check, "set `proved = False`")

    # 2b. Adding an unproved module indirectly via an edited .bzl constant is refused
    rbzl = MiniRepo(tmp / "bzl_const")
    rbzl.write(
        "rattle/library/core/BUILD.bazel",
        'load("//bazel:consts.bzl", "CORE_UNPROVED")\nload("//bazel:rules.bzl", "rattle_library")\nrattle_library(name = "core", unproved = CORE_UNPROVED)\n',
    )
    rbzl.commit("use bzl const")
    rbzl._git("branch", "-f", "main", "HEAD")
    rbzl.write("rattle/bazel/consts.bzl", 'CORE_UNPROVED = ["mem-unproved", "sneaky-via-bzl"]\n')
    _expect_fail(rbzl.check, "added `unproved` module `sneaky-via-bzl`")

    # 3. Positive: removing unproved module, proved = False inside rattle/tests/ or */tests/**, proved comprehension
    rp = MiniRepo(tmp / "pos")
    rp.write("rattle/library/core/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_library")\n[rattle_library(name = n) for n in ["core"]]\n')
    rp.write("rattle/tests/foo/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_binary")\nrattle_binary(name = "foo", proved = False)\n')
    rp.write("rattle/compiler/foo/tests/BUILD.bazel", 'load("//bazel:rules.bzl", "rattle_binary")\nrattle_binary(name = "t", proved = False)\n')
    _expect_pass(rp.check)


def test_antt_cargo_profiles(tmp: Path) -> None:
    bad_cases = [
        (
            "no_overflow_release",
            "antt/Cargo.toml",
            "[workspace]\n[profile.release]\n[profile.release.package.antt-appendvec]\ndebug-assertions = true\n",
            "[profile.release] must have effective `overflow-checks = true`",
        ),
        (
            "release_dbg_true_no_overflow",
            "antt/Cargo.toml",
            "[workspace]\n[profile.release]\ndebug-assertions = true\n",
            "[profile.release] must have effective `overflow-checks = true`",
        ),
        (
            "no_appendvec_dbg",
            "antt/Cargo.toml",
            "[workspace]\n[profile.release]\noverflow-checks = true\n",
            "[profile.release] must have effective `package.antt-appendvec.debug-assertions = true`",
        ),
        (
            "dev_overflow_false",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML.replace("debug = 0", "debug = 0\noverflow-checks = false"),
            "[profile.dev] must have effective `overflow-checks = true`",
        ),
        (
            "dev_dbg_false",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML.replace("debug = 0", "debug = 0\ndebug-assertions = false"),
            "[profile.dev] must have effective `overflow-checks = true`",
        ),
        (
            "test_dbg_false",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML + "\n[profile.test]\ndebug-assertions = false\n",
            "[profile.test] must have effective `overflow-checks = true`",
        ),
        (
            "dev_star_pkg_dbg_false",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML + '\n[profile.dev.package."*"]\ndebug-assertions = false\n',
            "[profile.dev] must have effective `package.antt-appendvec.debug-assertions = true`",
        ),
        (
            "custom_profile_bad",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML + '\n[profile.fast]\ninherits = "release"\noverflow-checks = false\n',
            "[profile.fast] must have effective `overflow-checks = true`",
        ),
        (
            "custom_missing_inherits",
            "antt/Cargo.toml",
            BASE_ANTT_CARGO_TOML + "\n[profile.fast]\nopt-level = 2\n",
            "missing 'inherits'",
        ),
        (
            "bootstrap_missing_dbg",
            "rattle/bootstrap/image/Cargo.toml",
            "[package]\nname = \"antt-facade\"\n[profile.release]\noverflow-checks = true\n",
            "[profile.release] must have effective `package.antt-appendvec.debug-assertions = true`",
        ),
        (
            "invalid_toml",
            "antt/Cargo.toml",
            "[profile.release\noverflow-checks = true\n",
            "invalid TOML",
        ),
    ]
    for label, path, content, expected in bad_cases:
        r = MiniRepo(tmp / label)
        r.write(path, content)
        _expect_fail(r.check, expected)

    # Positive: custom profile inheriting valid release passes
    rp = MiniRepo(tmp / "custom_ok")
    rp.write("antt/Cargo.toml", BASE_ANTT_CARGO_TOML + '\n[profile.fast]\ninherits = "release"\nlto = false\n')
    _expect_pass(rp.check)

    # Also test _parse_toml_fallback directly (Python <3.11 / stock macOS path)
    parsed = ci._parse_toml_fallback(
        '[workspace.dependencies]\nmimalloc = { version = "0.1", features = ["a", "b"] }\n'
        "[profile.release]\noverflow-checks = true\npackage.antt-appendvec.debug-assertions = true\n",
        "test.toml",
    )
    assert parsed["workspace"]["dependencies"]["mimalloc"]["features"] == ["a", "b"]
    assert parsed["profile"]["release"]["overflow-checks"] is True
    assert parsed["profile"]["release"]["package"]["antt-appendvec"]["debug-assertions"] is True
    try:
        ci._parse_toml_fallback("[profile.release\noverflow-checks = true\n", "bad.toml")
    except ci.InvariantParseError as exc:
        assert "invalid TOML" in str(exc), f"expected 'invalid TOML' in fallback error, got {exc}"
    else:
        raise AssertionError("expected _parse_toml_fallback to fail on malformed header")


def test_skill_symlinks_and_frontmatter(tmp: Path) -> None:
    r1 = MiniRepo(tmp / "dangling")
    r1.symlink(".agents/skills/broken", "../../skills/does-not-exist")
    _expect_fail(r1.check, "dangling skill symlink")

    r2 = MiniRepo(tmp / "missing_md")
    (r2.root / "skills/empty").mkdir(parents=True, exist_ok=True)
    r2.symlink(".claude/skills/empty", "../../skills/empty")
    _expect_fail(r2.check, "missing readable SKILL.md")

    r3 = MiniRepo(tmp / "bad_fm")
    r3.write("skills/sample/SKILL.md", "---\nname: sample\n---\nNo description\n")
    _expect_fail(r3.check, "missing non-empty 'description:'")

    # Dotfiles like macOS .DS_Store inside skills/ do not cause false failures
    r4 = MiniRepo(tmp / "ds_store")
    r4.write("skills/.DS_Store", "junk")
    _expect_pass(r4.check)


def test_allowlist_mechanism(tmp: Path) -> None:
    # 1. Valid allowlist lets intentional new axiom + extern "Rust" + build axiom through AND reports additions
    r1 = MiniRepo(tmp / "allow_ok")
    r1.write("rattle/logic/demo/src/New.antt", "axiom pub intended_ax : ℕ\n")
    r1.write(
        "rattle/compiler/antt/src/facade.rt",
        '#[rust_path = "antt_facade"]\nunsafe extern "Rust" {\n    pub type Path;\n    pub safe fn existing();\n    pub safe fn intended_fn();\n}\n',
    )
    r1.write(
        "scripts/invariants-allowlist.txt",
        "# Allowlist\n"
        "antt-axiom rattle/logic/demo/src/New.antt:intended_ax  # reviewed intentional axiom\n"
        "extern-rust rattle/compiler/antt/src/facade.rt:fn:intended_fn  # reviewed facade call\n",
    )
    res = _expect_pass(r1.check)
    added_lines = [e.raw_line for e in res.allowlist_additions]
    assert len(added_lines) == 2, f"expected 2 allowlist additions, got {added_lines}"
    assert any("intended_ax" in line for line in added_lines)
    assert any("intended_fn" in line for line in added_lines)
    # Also verify CLI prints every newly added allowlist line
    proc = subprocess.run(
        [sys.executable, str(SCRIPT_DIR / "check_invariants.py"), "--repo-root", str(r1.root)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    assert proc.returncode == 0, f"expected CLI exit 0, got {proc.returncode}: {proc.stderr}"
    assert "ALLOWLIST ADDITION" in proc.stdout and "intended_ax" in proc.stdout and "intended_fn" in proc.stdout, (
        f"expected printed allowlist additions in stdout, got:\n{proc.stdout}"
    )

    # 2. Wildcards and malformed allowlist lines fail closed
    r2 = MiniRepo(tmp / "allow_wildcard")
    r2.write("scripts/invariants-allowlist.txt", "antt-axiom rattle/logic/*:foo\n")
    _expect_fail(r2.check, "wildcards are forbidden")

    r3 = MiniRepo(tmp / "allow_unknown_kind")
    r3.write("scripts/invariants-allowlist.txt", "bogus-kind some/key\n")
    _expect_fail(r3.check, "unknown allowlist kind")


ALL_TESTS: list[tuple[str, Callable[[Path], None]]] = [
    ("clean_baseline_passes", test_clean_baseline_passes),
    ("unresolved_merge_base_fails_closed", test_unresolved_merge_base_fails_closed),
    ("antt_axioms_negative_and_positive", test_antt_axioms_negative_and_positive),
    ("rattle_dialect_rs_extern_and_attrs", test_rattle_dialect_rs_extern_and_attrs),
    ("build_bazel_starlark_evaluator", test_build_bazel_starlark_evaluator),
    ("antt_cargo_profiles", test_antt_cargo_profiles),
    ("skill_symlinks_and_frontmatter", test_skill_symlinks_and_frontmatter),
    ("allowlist_mechanism", test_allowlist_mechanism),
]


def run_self_tests() -> int:
    start = time.monotonic()
    failed = 0
    # Isolate hermetic MiniRepo tests from outer quest/git environment variables and global git config.
    env_keys = ("QUEST_BASE", "QUEST_LAND_BASE", "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_CONFIG_GLOBAL", "GIT_CONFIG_NOSYSTEM")
    saved_env = {k: os.environ.pop(k, None) for k in env_keys}
    os.environ["GIT_CONFIG_GLOBAL"] = "/dev/null"
    os.environ["GIT_CONFIG_NOSYSTEM"] = "1"
    try:
        with tempfile.TemporaryDirectory(prefix="rattle-invariants-selftest-") as td:
            base = Path(td)
            template_dir = base / "_template"
            MiniRepo(template_dir, with_main_branch=True)
            MiniRepo.set_template(template_dir)
            try:
                for name, fn in ALL_TESTS:
                    try:
                        fn(base / name)
                    except Exception as exc:
                        failed += 1
                        print(f"FAIL [self-test] {name}: {exc}", file=sys.stderr)
                    else:
                        print(f"PASS [self-test] {name}")
            finally:
                MiniRepo.set_template(None)
    finally:
        for k in ("GIT_CONFIG_GLOBAL", "GIT_CONFIG_NOSYSTEM"):
            os.environ.pop(k, None)
        for k, v in saved_env.items():
            if v is not None:
                os.environ[k] = v
    elapsed = time.monotonic() - start
    if failed:
        print(f"error: [self-test] {failed}/{len(ALL_TESTS)} test group(s) failed ({elapsed:.2f}s)", file=sys.stderr)
        return 1
    print(f"[self-test] ALL {len(ALL_TESTS)} test groups passed ({elapsed:.2f}s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(run_self_tests())
