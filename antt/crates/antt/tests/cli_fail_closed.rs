// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Status is part of the contract, including for queries, reports and a second run from cache.

mod common;

use std::{fs, path::PathBuf, process::Command};

struct Room(PathBuf);

const FILE: &str = "src/Lib.antt";
const CONFIG: &str = "antt-project.json";
const OK: &str = "abbrev x : Type 1\nx = Type 0\n";

impl Room {
    fn new() -> Self {
        let room = Self(std::env::temp_dir().join(format!("antt-status-{}", common::unique())));
        fs::create_dir_all(room.0.join("src")).unwrap();
        room.put(CONFIG, r#"{"name":"lib"}"#);
        room.put(FILE, OK);
        room
    }

    fn put(&self, path: &str, value: &str) {
        fs::write(self.0.join(path), value).unwrap();
    }

    #[track_caller]
    fn run(&self, args: &[&str], want: i32) -> String {
        self.cached(args, want, self.0.join("cache"))
    }

    #[track_caller]
    fn cached(&self, args: &[&str], want: i32, cache: PathBuf) -> String {
        let out = Command::new(common::antt_program())
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("XDG_CACHE_HOME", self.0.join("xdg"))
            .env("ANTT_CACHE_DIR", cache)
            .args(args)
            .output()
            .unwrap();
        let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert_eq!(out.status.code(), Some(want), "{args:?}: {said}");
        said
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn no_override_falls_through_to_a_personal_cache() {
    let room = Room::new();
    room.cached(&["check", "."], 0, "".into());
    assert!(
        room.cached(&["check", "."], 2, ".cache".into())
            .contains("ANTT_CACHE_DIR")
    );
    assert!(!room.0.join("xdg").exists() && !room.0.join(".cache").exists());
    for args in [
        &["check", ".", "--recheck-links"][..],
        &["check", "--recheck-links", "--no-cache", "."],
        &["check", "--recheck-links", "-records", "."],
        &["check", "--interfaces", "--recheck-links", "records", "."],
        &[
            "interface",
            "--recheck-links",
            "--no-cache",
            ".",
            "out.iantt",
        ],
    ] {
        assert!(room.run(args, 2).contains("--recheck-links"));
    }
}

#[test]
fn an_open_goal_is_never_success() {
    let room = Room::new();
    room.put(FILE, "x : Type 1\nx = ?\n");
    for path in [FILE, "."] {
        room.run(&["check", path], 1);
        room.run(&["check", "--allow-holes", path], 4);
        let report = room.run(&["report", "--allow-holes", path], 4);
        assert!(report.contains("accepted:with-holes"), "{report}");
    }
}

#[test]
fn a_declaration_does_not_hide_an_unchecked_child() {
    let room = Room::new();
    room.put("src/Bad.antt", "bad : Missing\n");
    // (a declaration may begin with a word of its own, or with its name)
    for text in [OK, "x : Type 1\nx = Type 0\n"] {
        for gap in ["\n", "\n\n", " -- a note\n"] {
            room.put(FILE, &format!("pub mod Bad{gap}{text}"));
            assert!(room.run(&["check", FILE], 1).contains("--single-file"));
            room.run(&["check", "--single-file", FILE], 0);
            room.run(&["check", "."], 1);
        }
    }
}

#[test]
fn a_block_that_is_opened_again_is_no_unchecked_child() {
    let room = Room::new();
    let text = "pub data N : Type 0 where
  z : N

mod X (n : N) where
  pub f : N
  f = n

mod X n where
  pub g : N
  g = n
";
    room.put(FILE, text);
    for path in [FILE, "."] {
        room.run(&["check", path], 0);
    }
}

#[test]
fn a_child_is_checked_under_the_name_of_what_is_mounted_there() {
    let room = Room::new();
    fs::create_dir_all(room.0.join("dep/src")).unwrap();
    room.put("dep/antt-project.json", r#"{"name":"base"}"#);
    room.put(
        "dep/src/Lib.antt",
        "pub data Two : Type 0 where\n  two : Two\n",
    );
    let text =
        |head: &str, from: &str| format!("{head}from {from} use Two, two\n\nx : Two\nx = two\n");
    room.put(CONFIG, r#"{"name":"app","mounts":{"app.base":"dep"}}"#);
    room.put(FILE, &text("pub mod base\n\n", "app.base"));
    room.run(&["check", FILE], 0);
    // Nothing reads the library, so the child was not checked.
    room.put(FILE, &format!("pub mod base\n\n{OK}"));
    room.run(&["check", FILE], 1);
    // A library of the child's name that is mounted elsewhere does not stand for it.
    room.put(CONFIG, r#"{"name":"app","mounts":{"other":"dep"}}"#);
    room.put("src/base.antt", "bad : Missing\n");
    room.put(FILE, &text("pub mod base\n\n", "other"));
    assert!(room.run(&["check", FILE], 1).contains("--single-file"));
    room.run(&["check", "--single-file", FILE], 0);
}

#[test]
fn a_name_with_no_definition_is_not_refused_over_an_axiom() {
    let room = Room::new();
    room.put(
        FILE,
        "axiom given : Type 1\n\ndata Two : Type 0 where\n  two : Two\n",
    );
    room.put(CONFIG, r#"{"name":"lib","axioms":["lib.given"]}"#);
    room.run(&["check", FILE], 0);
    room.put(
        FILE,
        "pub mod Base\nuse Base\n\ndata Two : Type 0 where\n  two : Two\n",
    );
    room.put("src/Base.antt", "axiom pub given : Type 1\n");
    room.put(CONFIG, r#"{"name":"lib"}"#);
    for cmd in ["type", "nf"] {
        for name in ["Two", "mistyped"] {
            let said = room.run(&[cmd, FILE, name], 2);
            assert!(!said.contains("AxiomNotAccepted"), "{said}");
        }
    }
}

#[test]
fn partial_answers_and_axioms_need_separate_permission() {
    let room = Room::new();
    for cmd in ["print", "type", "nf"] {
        room.put(FILE, "axiom given : Type 1\n\nx : Type 1\nx = given\n");
        assert!(room.run(&[cmd, FILE, "x"], 1).contains("AxiomNotAccepted"));
        room.run(&[cmd, "--partial", FILE, "x"], 1);
        room.run(&[cmd, "--allow-axioms", "lib.given", FILE, "x"], 0);
        room.put(FILE, &format!("{OK}\nbad : Missing\n"));
        room.run(&[cmd, FILE, "x"], 1);
        room.run(&[cmd, "--partial", FILE, "x"], 0);
        room.put(FILE, "pub mod Base\nfrom Base use given\n");
        room.put("src/Base.antt", "axiom pub given : Type 1\n");
        room.run(&[cmd, FILE, "given"], 1);
        room.run(&[cmd, "--allow-axioms", "lib.Base.given", FILE, "given"], 0);
    }
}

#[test]
fn only_a_whole_project_can_reject_an_idle_entry() {
    let room = Room::new();
    for bad in [
        r#""src":"""#,
        r#""mounts":{"dep":""}"#,
        r#""axioms":[""]"#,
        r#""axioms":["x"]"#,
        r#""axioms":["lib..a"]"#,
        r#""axioms":["lib.X.a","lib.X.a"]"#,
    ] {
        room.put(CONFIG, &format!(r#"{{"name":"lib",{bad}}}"#));
        room.run(&["check", "."], 2);
    }
    fs::create_dir_all(room.0.join("dep/src")).unwrap();
    room.put("dep/antt-project.json", r#"{"name":"dep"}"#);
    room.put("dep/src/Lib.antt", "");
    let mut project = serde_json::json!({"name":"lib", "src":room.0.join("src"), "mounts":{"d": room.0.join("dep")}});
    room.put(CONFIG, &project.to_string());
    room.run(&["check", "."], 0);
    project["axioms"] = serde_json::json!(["lib.gone"]);
    room.put(CONFIG, &project.to_string());
    room.run(&["check", FILE], 0);
    assert!(room.run(&["check", "."], 1).contains(", 1 unused axiom,"));
    let report = room.run(&["report", "."], 1);
    assert!(
        report.contains("rejected:user") && report.contains("axioms_unused"),
        "{report}"
    );
    room.put(FILE, "x : Type 1\nx = ?\n");
    assert!(
        room.run(&["check", "--allow-holes", "."], 4)
            .contains(", 1 with holes,")
    );
    let report = room.run(&["report", "--allow-holes", "."], 4);
    assert!(report.contains("\"modules_with_holes\": 1"), "{report}");
}

#[cfg(unix)]
#[test]
fn formatting_a_link_requires_permission() {
    let room = Room::new();
    let original = "x    : Type 1\nx  = Type 0\n";
    room.put(FILE, original);
    let link = room.0.join("link.antt");
    std::os::unix::fs::symlink(FILE, &link).unwrap();
    assert!(
        room.run(&["fmt", "link.antt"], 2)
            .contains("--follow-symlinks")
    );
    assert_eq!(fs::read_to_string(room.0.join(FILE)).unwrap(), original);
    room.run(&["fmt", "--follow-symlinks", "link.antt"], 0);
    assert!(link.is_symlink());
    assert_ne!(fs::read_to_string(room.0.join(FILE)).unwrap(), original);
}

#[test]
fn replacing_a_project_after_preflight_does_not_change_the_check() {
    use antt_elab::{
        project::{Files, Snapshot},
        session::{CheckOptions, try_check_path},
    };
    let room = Room::new();
    let path = room.0.join(FILE);
    let snapshot = Snapshot::of(&path);
    let mut formatting = Files::default();
    let first = formatting.for_formatting(&path).unwrap().unwrap();
    room.put(CONFIG, r#"{"name":"other","unknown":true}"#);
    assert!(Snapshot::of(&path).project().is_err());
    assert_eq!(
        formatting.for_formatting(&path).unwrap().unwrap().libraries[0].name,
        first.libraries[0].name
    );
    antt_terms::with_large_stack(move |stack| {
        let mut opts = CheckOptions::on(stack);
        opts.project = Some(snapshot);
        let checked = try_check_path(&path, OK, opts).unwrap_or_else(|_| panic!("session refused"));
        assert!(checked.verdict().builds());
        assert!(checked.globals.lookup("lib.x").is_some());
    });
}

#[cfg(unix)]
#[test]
fn inaccessible_source_roots_are_refused() {
    use std::os::unix::fs::PermissionsExt;
    let room = Room::new();
    room.put(CONFIG, r#"{"name":"lib","src":"closed/src"}"#);
    let dir = room.0.join("closed");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    // A privileged test process may still resolve it.
    if dir
        .join("src")
        .canonicalize()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
    {
        assert!(room.run(&["check", "."], 2).contains("no real path"));
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
}
