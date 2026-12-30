// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! The refusal of a pattern's variable that is spelled like a constructor of its type, through the command line: its place, the
//! exit status, the kind in `antt report`'s JSON, and, above all, that a run over the cache refuses it again, also where the file has been
//! edited elsewhere.

mod common;

use std::process::Command;

const NAT: &str = "pub data ℕ : Type 0 where\n  zero : ℕ\n  suc : ℕ → ℕ\n";
/// `zero` is imported as `z0` alone, so the nested `zero` binds a variable.
const APP: &str = "from l.Nat use ℕ, suc\nfrom l.Nat use zero as z0\n\nabbrev pub p : ℕ → ℕ\np = elim [ z0 ↦ z0 | suc zero ↦ z0 ]\n";
/// What follows the place.
const SAYS: &str = ": Scope: in `p`: this pattern binds a variable spelled like a constructor: `zero` matches every `ℕ` here";

/// A project in a folder of its own, removed on drop.
struct Project(std::path::PathBuf);

impl Project {
    fn new(tag: &str) -> Project {
        let dir = option_env!("CARGO_TARGET_TMPDIR")
            .map_or_else(std::env::temp_dir, std::path::PathBuf::from)
            .join(format!(
                "antt-like-a-constructor-{tag}-{}",
                std::process::id()
            ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("a directory");
        let project = r#"{"name": "l"}"#;
        common::write(dir.join("antt-project.json"), project).expect("a file");
        common::write(dir.join("src/Nat.antt"), NAT).expect("a file");
        common::write(dir.join("src/App.antt"), APP).expect("a file");
        Project(dir)
    }

    /// The exit status, standard output, and both streams.
    fn antt(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(common::antt_program())
            .env("ANTT_CACHE_DIR", self.0.join("cache"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("antt runs");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let all = stdout.clone() + &String::from_utf8_lossy(&out.stderr);
        (out.status.code(), stdout, all)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The places at which the refusal is printed. (A check of a folder writes a file's path with `./` before it.)
fn places(all: &str) -> Vec<&str> {
    all.lines()
        .filter_map(|line| line.trim_start_matches("./").split_once(SAYS))
        .map(|(place, _)| place)
        .collect()
}

/// The nested `zero` of [`APP`].
const AT: &str = "src/App.antt:5:26";

#[test]
fn it_is_an_error_and_the_text_is_refused() {
    let p = Project::new("label");
    for args in [
        &["check", "--no-cache", "-j", "1", "."][..],
        &["check", "--no-cache", "src/App.antt"][..],
    ] {
        let (code, _, all) = p.antt(args);
        assert_eq!(code, Some(1), "{args:?}:\n{all}");
        assert_eq!(places(&all), [AT], "{args:?}:\n{all}");
        for label in [
            ": note: this pattern binds",
            ": warning: this pattern binds",
        ] {
            assert!(!all.contains(label), "{args:?}:\n{all}");
        }
    }
}

#[test]
fn the_report_gives_it_a_kind() {
    let p = Project::new("json");
    let (code, stdout, all) = p.antt(&["report", "--no-cache", "src/App.antt"]);
    assert_eq!(code, Some(1), "{all}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("JSON");
    assert_eq!(doc["verdict"], "rejected:user", "{stdout}");
    let errors: Vec<&serde_json::Value> = (doc["declarations"].as_array().expect("a list").iter())
        .flat_map(|d| d["errors"].as_array().expect("a list"))
        .collect();
    assert_eq!(errors.len(), 1, "{stdout}");
    assert_eq!(errors[0]["kind"], "Scope", "{stdout}");
}

#[test]
fn a_type_that_takes_too_long_is_told_over_the_cache_too() {
    let p = Project::new("dear");
    let app = "from l.Nat use ℕ, zero, suc\n\ndata Side : Type 0 where\n  up : Side\n\nabbrev Slow : ℕ → Type 0\nSlow zero = Side\nSlow (suc n) = Slow n\n\ndata Holder : Type 0 where\n  none : Holder\n  holding : Slow 200000 → Holder\n\nabbrev p : Holder → ℕ\np none = zero\np (holding op) = zero\n";
    let says = "Scope: in `p`: this pattern binds a variable at a type that takes too long to compute: `op`";
    let before = "abbrev p : Holder → ℕ\n";
    let edited = app.replace(before, &format!("abbrev q : ℕ\nq = zero\n\n{before}"));
    for (text, at) in [(app, "16:12"), (app, "16:12"), (&edited, "19:12")] {
        common::write(p.0.join("src/App.antt"), text).expect("a file");
        let (code, _, all) = p.antt(&["check", "-j", "1", "."]);
        let told = all.contains(&format!("src/App.antt:{at}: {says}"));
        assert!(code == Some(1) && told, "{all}");
    }
}

/// A variable that the text goes on to use was meant as one, so its type's cost refuses nothing.
#[test]
fn a_used_variable_at_a_type_that_takes_too_long_is_only_told() {
    let p = Project::new("dear-used");
    let app = "from l.Nat use ℕ, zero, suc\n\ndata Side : Type 0 where\n  up : Side\n\nabbrev Slow : ℕ → Type 0\nSlow zero = Side\nSlow (suc n) = Slow n\n\ndata Holder : Type 0 where\n  none : Holder\n  holding : Slow 200000 → Holder\n\nabbrev p : Holder → Holder\np none = none\np (holding op) = holding op\n";
    common::write(p.0.join("src/App.antt"), app).expect("a file");
    let (code, _, all) = p.antt(&["check", "--no-cache", "-j", "1", "."]);
    let says =
        "warning: this pattern binds a variable at a type that takes too long to compute: `op`";
    assert!(code == Some(0) && all.contains(says), "{all}");
}

#[test]
fn a_run_over_the_cache_says_it_again() {
    let p = Project::new("cache");
    let over_the_cache = &["check", "-j", "1", "."];
    let (code, _, cold) = p.antt(over_the_cache);
    assert_eq!((code, places(&cold)), (Some(1), vec![AT]), "{cold}");
    // nothing has changed
    let (code, _, warm) = p.antt(over_the_cache);
    assert_eq!((code, places(&warm)), (Some(1), vec![AT]), "{warm}");
    // a declaration is put in BEFORE `p`: the refusal's place moves with the text, three lines down
    let before = "abbrev pub p : ℕ → ℕ\n";
    let edited = APP.replace(before, &format!("abbrev pub q : ℕ\nq = z0\n\n{before}"));
    common::write(p.0.join("src/App.antt"), edited).expect("a file");
    let (code, _, edited) = p.antt(over_the_cache);
    assert_eq!(
        (code, places(&edited)),
        (Some(1), vec!["src/App.antt:8:26"]),
        "{edited}"
    );
    // the constructor is written, and the text is accepted
    common::write(
        p.0.join("src/App.antt"),
        APP.replace("suc zero ↦ z0", "suc ℕ.zero ↦ z0 | suc (suc n) ↦ n"),
    )
    .expect("a file");
    let (code, _, followed) = p.antt(over_the_cache);
    assert_eq!((code, places(&followed)), (Some(0), vec![]), "{followed}");
}
