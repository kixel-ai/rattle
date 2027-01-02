// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What the elaborator wrote: checked files, and prints.

use super::*;
use antt_elab::session::kernel::judged;
use antt_text::session::{print_items, with_what_they_mention};
use antt_text::{Pool, Session};

const TWO: &str = "pub data Two : Type 0 where\n  a : Two\n  b : Two\n";

fn in_the_tree(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

impl Scratch {
    /// Checks a library `l` with these modules into the cache folder `into`.
    fn checked(&self, into: &str, modules: &[(&str, &str)]) -> String {
        let project = format!("{into}.project");
        self.put(&format!("{project}/antt-project.json"), "{\"name\": \"l\"}");
        let lines = modules.iter().map(|it| format!("pub mod {}\n", it.0));
        self.put(&format!("{project}/src/Lib.antt"), String::from_iter(lines));
        for (name, text) in modules {
            self.put(&format!("{project}/src/{name}.antt"), text);
        }
        filled(self.0.join(project), self.at(into))
    }
}

#[test]
fn libraries_are_checked_again() {
    let dir = Scratch::new("lib");
    let into = filled(in_the_tree("lib"), dir.at("lib"));
    let words = [
        "\"std.Nat.add_comm\" : (",
        "data \"std.Nat.ℕ\"",
        "axioms: none",
    ];
    ends(&["--show", "std.Nat.add_comm", &into], 0, &words);
    let into = filled(in_the_tree("fixtures/native/accept"), dir.at("native"));
    ends(&["--allow-native-ext", "nat,char,string", &into], 0, &[]);
    ends(&[&into], 1, &["pass --allow-native-ext char,nat,string"]);
}

/// Compared part by part, the two calls go down to the end of their fuel.
#[test]
fn two_calls_on_much_fuel_are_computed() {
    let text = "from Prim.Native.Nat use suc, zero, ℕ\n\ndata B : Type 0 where\n  yes no : B\n\n\
        abbrev some : ℕ → B\nsome zero = no\nsome (suc _) = yes\n\n\
        abbrev climb : ℕ → B → ℕ → ℕ → ℕ\nclimb zero b j n = j\nclimb (suc d) yes j n = j\n\
        climb (suc d) no j n = climb d (some j) (suc j) n\n\n\
        abbrev size : ℕ → ℕ\nsize n = climb n no 0 n\n\n\
        t : Path ℕ (size 100000000) (size 100000001)\nt = λ _. size 100000000\n";
    let dir = Scratch::new("fuel");
    let into = dir.checked("fuel", &[("M", text)]);
    let args = ["--allow-native-ext", "nat", "--memory-limit", "512MiB"];
    ends(&[&args[..], &[&into]].concat(), 0, &["passed"]);
}

/// The type of `p` is cheap to check while `F` is shut, and has no end where it is open.
#[test]
fn the_type_of_a_body_that_is_opened_is_checked_apart() {
    let twice = |k| {
        format!(
            "abbrev k{k} : Type 0 → Type 0\nk{k} A = k{0} (k{0} A)\n\n",
            k - 1
        )
    };
    let text =
        String::from("data N : Type 0 where\n  z : N\n\nabbrev k0 : Type 0 → Type 0\nk0 A = A\n\n")
            + &String::from_iter((1..=40).map(twice))
            + "F : Type 0\nF = k40 N\n\nabbrev w : F → F\nw a = a\n\n\
           abbrev R : (x y : F) → Id F x y → Type 0\nR x y e = N\n\n\
           p : (a : F) → R (w (coe 0 1 (_. F) a)) (coe 0 1 (_. F) a) refl\nunfolding F\np a = z\n\n\
           q : (a : F) → Id N (p a) z\nunfolding p\nq a = refl\n";
    let dir = Scratch::new("apart");
    let into = dir.checked("apart", &[("M", &text)]);
    ends(
        &["--kernel", "new", "--step-limit", "1000000", &into],
        0,
        &["passed"],
    );
}

#[test]
fn a_statement_that_is_too_long_as_a_tree_is_not_shown() {
    let hash = |leaf: &str| {
        let nest = format!("{}{leaf}{}", "(dup ".repeat(40), ")".repeat(40));
        let text = format!(
            "data U : Type 0 where\n  tt uu : U\n\ndata Q {{A : Type 0}} (a : A) : Type 0 where\n  q : Q a\n\n\
             abbrev dup : {{A : Type 0}} → A → A × A\ndup a = (a, a)\n\nrecord R : Type 0 where\n  it : Q {nest}\n\n\
             t : R → Q {nest}\nt _ = q\n"
        );
        let dir = Scratch::new("tree");
        let into = dir.checked("tree", &[("M", &text)]);
        let args = ["--show", "l.M.t", &into];
        ends(&args, 3, &["as a tree", "it rests on", "all was accepted"]);
        let hashes = |args: &[&str]| {
            let said = core(args).1;
            let all = said
                .lines()
                .filter(|it| it.starts_with("-- content hash of "));
            Vec::from_iter(all.map(String::from))
        };
        let asked = [&["--hashes"], &args[..]].concat();
        ends(&asked, 0, &["it rests on", "passed"]);
        let (cut, all) = (hashes(&args), hashes(&asked));
        assert!(
            cut.len() == 2 && all.len() == 5 && all.ends_with(&cut),
            "{all:?}"
        );
        all
    };
    let (tt, uu) = (hash("tt"), hash("uu"));
    assert!(tt[..3] == uu[..3] && tt[3] != uu[3] && tt[4] != uu[4]);
}

#[test]
fn a_print_with_literals_reads_back_as_the_same_trees() {
    antt_terms::with_large_stack(|stack| {
        let made = check(&in_the_tree("fixtures/native/accept"), None, stack).globals;
        let is_own = |it| !item_name(&made, it).expect("held").starts_with("Prim.");
        let is_the_kernels = |it: &ItemRef| matches!(*it, ItemRef::Def(d) if made.is_prelude(d));
        let all = Vec::from_iter(made.item_refs().filter(|it| !is_the_kernels(it)));
        let own = with_what_they_mention(&made, &all, &is_own, &|_| None);
        let text = print_items(&made, &own, stack).expect("it is printed");
        for it in ["\\nat ", "\\char ", "\\string "] {
            assert!(text.contains(it), "{it}");
        }
        let mut read = judged(Globals::on(stack).with_natives(made.natives()));
        built_in::load(&mut read, &Pool::new(0)).expect("it is checked");
        Session::on_globals(&mut read)
            .load(&text)
            .expect("it is checked");
        let read = hashes(&read);
        let other = Vec::from_iter(
            hashes(&made)
                .into_iter()
                .filter(|it| read.get(it.0) != Some(&it.1)),
        );
        assert!(other.is_empty(), "{other:?}");
    });
}

#[test]
fn what_a_check_left_unfinished_is_told_as_missing() {
    let dir = Scratch::new("unfinished");
    let hole = format!("{TWO}\npub h : Two\nh = ?\n");
    let into = dir.checked("hole", &[("A", &hole)]);
    let args = ["--allow-axioms", "l.A.h", &into];
    ends(&args, 1, &["missing: ", "has holes", "not whole"]);
    let above = "from l.A use Two, a\n\npub t : Two\nt = a\n";
    let by_path = "pub t : Type 1\nt = Type 0\n\nu : l.A.Two\nu = l.A.a\n";
    for (tag, text) in [("use", above), ("path", by_path)] {
        let into = dir.checked(tag, &[("A", TWO), ("B", text)]);
        ends(&[&into], 0, &["3 modules checked"]);
        std::fs::remove_file(format!("{into}/l.A.oantt")).expect("it is there");
        ends(&[&into], 1, &["l.B.oantt"]);
    }
}

/// tests/core seals its files by its own copy of the rule. These two kinds are sealed by the elaborator's.
#[test]
fn a_part_and_a_file_with_no_reads_are_sealed_as_the_elaborator_seals_them() {
    let dir = Scratch::new("sealed");
    let into = dir.checked("c", &[("A", TWO)]);
    let file = std::fs::read(format!("{into}/l.A.oantt")).expect("it is there");
    let key = b"--@ reads complete ";
    let from = file.windows(key.len()).position(|it| it == key);
    let (before, rest) = file.split_at(from.expect("it is there"));
    let (line, rest) = rest.split_at(rest.iter().position(|&b| b == b'\n').expect("an end"));
    let reads = String::from_utf8_lossy(line)
        .rsplit(' ')
        .next()
        .map(str::parse);
    let rest = &rest[..rest.len() - reads.expect("a word").unwrap_or(0)];
    for (tag, parts, status, words) in [
        ("none", [before, b"--@ reads incomplete", rest], 0, "passed"),
        (
            "part",
            [before, b"--@ part 0\n", &file[before.len()..]],
            1,
            "statements alone",
        ),
    ] {
        let sealed = antt_elab::artifact::resealed(&parts.concat());
        dir.put(&format!("{tag}/l.A.oantt"), sealed.expect("it has a body"));
        ends(&[&dir.at(tag)], status, &[words]);
    }
}

#[test]
fn a_cache_needs_a_project_and_the_same_sources() {
    let dir = Scratch::new("project");
    let into = dir.checked(
        "c",
        &[
            ("A", TWO),
            ("B", "from l.A use Two, a\n\npub t : Two\nt = a\n"),
        ],
    );
    let project = dir.at("c.project");
    assert_eq!(invocation(&[&into]).0, 2);
    assert_eq!(
        invocation(&["--project", &project, "--unchecked-cache-only", &into]).0,
        2
    );
    ends(
        &[
            "--project",
            &project,
            "--kernel",
            "new",
            "--show",
            "l.B.t",
            &into,
        ],
        0,
        &["axioms: none"],
    );
    dir.put("c.project/src/A.antt", format!("{TWO}\n"));
    ends(&["--project", &project, &into], 1, &["source hash differs"]);
    ends(&[&into], 0, &["passed"]);
}

/// The extensions that come with antt add nothing to a module's source hash, so the core checker needs none of what the elaborator would add for a host's.
#[test]
fn a_project_with_native_extensions_is_checked_against_its_sources() {
    let dir = Scratch::new("project-native");
    dir.put(
        "p/antt-project.json",
        r#"{"name":"l","native-extensions":["nat"]}"#,
    );
    let text = "from Prim.Native.Nat use ℕ, suc\n\npub t : ℕ → ℕ\nt n = suc (suc n)\n";
    dir.put("p/src/Lib.antt", text);
    let (into, project) = (filled(dir.0.join("p"), dir.at("c")), dir.at("p"));
    let args = [
        "--project",
        &project,
        "--allow-native-ext",
        "nat",
        "--show",
        "l.t",
        &into,
    ];
    ends(&args, 0, &["passed"]);
    dir.put("p/src/Lib.antt", format!("{text}\n"));
    ends(&args, 1, &["source hash differs"]);
}

#[test]
fn axiom_items_can_contain_slashes_but_module_paths_cannot() {
    let dir = Scratch::new("axiom-name");
    let project = dir.at("project");
    dir.put(
        "project/antt-project.json",
        r#"{"name":"l","axioms":["l.//-comm"]}"#,
    );
    dir.put("project/src/Lib.antt", "axiom pub //-comm : Type 0\n");
    let into = filled(dir.0.join("project"), dir.at("cache"));
    ends(&["--project", &project, &into], 1, &["does not name them"]);
    ends(
        &[
            "--project",
            &project,
            "--allow-axiom",
            "l.//-comm",
            "--strict-axioms",
            &into,
        ],
        0,
        &["passed"],
    );
    ends(
        &["--project", &project, "--allow-axiom", "l/A.x", &into],
        2,
        &["invalid axiom name"],
    );
}

#[test]
fn mount_aliases_are_part_of_the_source_hash() {
    let dir = Scratch::new("project-alias");
    dir.put("dep/antt-project.json", r#"{"name":"base"}"#);
    dir.put("dep/src/Lib.antt", TWO);
    let project = |alias: &str| {
        dir.put(
            "app/antt-project.json",
            format!(r#"{{"name":"app","mounts":{{"{alias}":"../dep"}}}}"#),
        )
    };
    project("short");
    dir.put(
        "app/src/Lib.antt",
        "from short use Two, a\n\npub t : Two\nt = a\n",
    );
    let into = filled(dir.0.join("app"), dir.at("cache"));
    let app = dir.at("app");
    let args = [
        "--project",
        &app,
        "--kernel",
        "new",
        "--show",
        "app.t",
        &into,
    ];
    ends(&args, 0, &["passed"]);
    project("changed");
    ends(&args, 1, &["source hash differs"]);
}

#[test]
fn a_fresh_seal_does_not_excuse_wrong_content_or_another_modules_views() {
    let dir = Scratch::new("consistency");
    let into = dir.checked(
        "c",
        &[
            ("A", TWO),
            ("B", "from l.A use Two, a\n\npub t : Two\nt = a\n"),
        ],
    );
    let project = dir.at("c.project");
    let args = ["--project", &project, &into];
    ends(&args, 0, &["passed"]);
    let file = "c/l.B.oantt";
    let original = std::fs::read(dir.at(file)).unwrap();
    let position = |key: &[u8]| {
        original
            .windows(key.len())
            .position(|it| it == key)
            .expect("the line")
    };
    let line = position(b"--@ content sha256:") + b"--@ content sha256:".len();
    let mut changed = original.clone();
    changed[line] = if changed[line] == b'a' { b'b' } else { b'a' };
    let reseal = |bytes: &[u8]| dir.put(file, antt_elab::artifact::resealed(bytes).unwrap());
    reseal(&changed);
    ends(&args, 1, &["content"]);
    let at = position(b"--@ exports ");
    for (kind, view) in [("import", "sha256:HASH -"), ("saw", "- sha256:HASH")] {
        let wrong = format!("--@ {kind} l.A {}\n", view.replace("HASH", &"0".repeat(64)));
        reseal(&[&original[..at], wrong.as_bytes(), &original[at..]].concat());
        ends(&args, 1, &["hash differs for l.A"]);
    }
    // The fast checksum omits the shows section. A change there must still break the seal.
    let numbers = |key: &[u8]| {
        let rest = &original[position(key) + key.len()..];
        std::str::from_utf8(&rest[..rest.iter().position(|&b| b == b'\n').unwrap()])
            .unwrap()
            .split(' ')
            .next_back()
            .unwrap()
            .parse::<usize>()
            .unwrap()
    };
    assert!(numbers(b"--@ shows ") > 0);
    let mut changed = original.clone();
    changed[original.len() - numbers(b"--@ reads ") - 1] ^= 1;
    dir.put(file, changed);
    ends(&[&into], 0, &["passed"]);
    ends(&args, 1, &["seal"]);
}

#[test]
fn every_other_cache_or_interface_must_be_selected_or_excluded() {
    let dir = Scratch::new("excluded");
    let into = dir.checked("c", &[("A", TWO)]);
    for extra in ["without-holes", "carried", "unexpected"] {
        let sub = dir.at(&format!("c/{extra}"));
        std::fs::create_dir(&sub).unwrap();
        ends(&[&into], 2, &["uninspected", extra]);
        ends(&["--exclude", &sub, &into], 0, &["excluded"]);
        std::fs::remove_dir(sub).unwrap();
    }
    for name in ["unread.iantt", ".iantt", "records/hidden.oantt"] {
        let file = dir.put(&format!("c/{name}"), "not a record");
        ends(&[&into], 2, &["uninspected"]);
        ends(&["--exclude", &file, &into], 0, &["excluded"]);
        std::fs::remove_file(file).unwrap();
    }
}
