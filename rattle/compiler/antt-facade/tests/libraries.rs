// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! How a project names its libraries, which of them see which, and what a check covers.

use std::path::PathBuf;

use antt_facade::Error;
use antt_facade::Files;
use antt_facade::Module;
use antt_facade::Path;
use antt_facade::Project;
use antt_facade::Report;
use antt_facade::Term;

const FIRST_FILE: u32 = 10;

fn path(name: &str) -> Path {
    let mut path = Path::default();
    name.split('.').for_each(|part| path.push(part));
    path
}

fn natural() -> Term {
    Term::global(path("Prim.Native.Nat"), "ℕ")
}

/// Each is a name and a text. Their location ids count from `FIRST_FILE`.
fn files(list: &[(&str, &str)]) -> Files {
    let mut files = Files::default();
    for ((name, text), location_id) in list.iter().zip(FIRST_FILE..) {
        files.add(name, text, location_id);
    }
    files
}

fn library(text: &str) -> Files {
    files(&[("Lib.antt", text)])
}

fn number(name: &str, value: u32) -> String {
    format!("from Prim.Native.Nat use ℕ\nabbrev pub {name} : ℕ\n{name} = {value}\n")
}

/// A path that belongs to this test.
fn own_folder(name: &str) -> PathBuf {
    let (process, thread) = (std::process::id(), std::thread::current().id());
    let test = format!("antt-libraries-{process}-{thread:?}");
    std::env::temp_dir().join(test).join(name)
}

/// Writes a library of one file, and adds it as a folder.
fn add_folder(project: &mut Project, name: &str, text: &str) {
    let folder = own_folder(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Lib.antt"), text).unwrap();
    project.add_folder(name, folder.to_str().unwrap());
}

fn report(project: Project) -> Report {
    antt_facade::check(project, own_folder("cache").to_str().unwrap(), 2)
}

fn check(project: Project) -> Result<(), Error> {
    let report = report(project);
    if report.is_accepted() {
        return Ok(());
    }
    Err(report.error(0))
}

#[track_caller]
fn assert_refused(project: Project, words: &str) {
    let error = check(project).unwrap_err();
    assert!(error.message().contains(words), "{error:?}");
}

#[test]
fn a_path_has_no_dash() {
    let mut project = Project::default();
    project.add_files(&path("A-B"), library(""));
    assert_refused(project, "may not contain");
}

#[test]
fn a_folder_hides_no_library() {
    for folder in ["A", "Prim", "A-B"] {
        let mut project = Project::default();
        add_folder(&mut project, folder, "");
        project.add_files(&path("A.B"), library(""));
        assert_refused(project, "can't be named");
    }
}

#[test]
fn the_library_with_the_longest_path_has_the_module() {
    let mut module = Module::default();
    let cited = Term::global(path("A.B"), "inner");
    module.define("it", natural(), cited, false, 0);

    let mut project = Project::default();
    project.add_files(&path("A"), library(""));
    project.add_files(&path("A.B"), library(&number("inner", 0)));
    project.add_module(&path("Own"), module);
    check(project).unwrap();
}

#[test]
fn a_folder_imports_only_earlier_ones() {
    let with_order = |names: [&str; 2]| {
        let mut project = Project::default();
        for name in names {
            match name {
                "Low" => add_folder(&mut project, name, &number("low", 0)),
                _ => add_folder(&mut project, name, "pub from Low use low\n"),
            }
        }
        project.add_files(&path("User"), library("pub from High use low\n"));
        project
    };

    check(with_order(["Low", "High"])).unwrap();
    assert_refused(with_order(["High", "Low"]), "cannot import");
}

#[test]
fn the_last_check_gets_a_folders_records_from_its_cache() {
    let cache = |step| own_folder(step).to_str().unwrap().to_string();
    let with_folder = || {
        let mut project = Project::default();
        add_folder(&mut project, "Low", &number("low", 0));
        project
    };

    let mut whole = with_folder();
    whole.check_whole("Low");
    assert!(antt_facade::check(whole, &cache("whole"), 2).is_accepted());

    let mut exporting = with_folder();
    exporting.add_cache(&cache("whole"));
    exporting.add_files(&path("Middle"), library("pub from Low use low\n"));
    exporting.export(&path("Middle"));
    let exported = antt_facade::check(exporting, &cache("exporting"), 2);

    let mut last = with_folder();
    last.add_cache(&cache("whole"));
    last.add_interface(exported.interface());
    last.add_files(&path("User"), library("pub from Middle use low\n"));
    check(last).unwrap();
}

#[test]
fn a_file_that_nothing_imports_is_checked() {
    let with_body = |body| {
        let text = format!("same : Type 0 → Type 0\nsame it = {body}\n");
        let mut project = Project::default();
        let list = [("Lib.antt", "mod Inner\n"), ("Inner.antt", &text)];
        project.add_files(&path("A"), files(&list));
        check(project)
    };

    with_body("it").unwrap();
    let error = with_body("?").unwrap_err();
    assert_eq!(error.location_id(), FIRST_FILE + 1, "{error:?}");
}

#[test]
fn an_opaque_body_is_hidden() {
    let is_seen = |opaque| {
        let mut module = Module::default();
        module.define("it", natural(), Term::Number(0), opaque, 0);

        let file = "from Own use it\nfrom Prim.Native.Nat use ℕ\nholds : Id ℕ it 0\nholds = refl\n";
        let mut project = Project::default();
        project.add_module(&path("Own"), module);
        project.add_files(&path("User"), library(file));
        check(project).is_ok()
    };

    assert!(is_seen(false));
    assert!(!is_seen(true));
}

#[test]
fn a_fingerprint_covers_the_module_of_an_item() {
    let fingerprint = |ty, body| {
        let [ty, body] = [ty, body].map(|module| Term::global(path(module), "it"));
        let mut module = Module::default();
        module.define("own", ty, body, false, 0);
        module.fingerprint().word(0)
    };

    assert_ne!(fingerprint("A", "B"), fingerprint("B", "A"));
}

const LISTS: &str = "pub from Prim.Native.Nat use suc, ℕ, suc, zero

pub data List (A : Type 0) : Type 0 where
  end : List A
  more : A → List A → List A

pub data Option (A : Type 0) : Type 0 where
  none : Option A
  some : A → Option A
";

#[test]
fn only_bytes_are_computed() {
    let computed = |text| {
        let mut module = Module::default();
        module.open(path("Lists"));
        let ty = Term::snippet("Option (List ℕ)", 0, 0, "");
        module.define("it", ty, Term::snippet(text, 0, 1, ""), false, 2);

        let mut project = Project::default();
        project.add_files(&path("Lists"), library(LISTS));
        project.add_module(&path("Own"), module);
        project.compute(&path("Own"), "it");

        let report = report(project);
        assert!(report.is_accepted(), "{:?}", report.error(0));
        report.computed(0).to_vec()
    };

    let bytes = "some (more 0 (more 255 (more (suc 6) (more (suc zero) end))))";
    assert_eq!(computed(bytes), [0, 255, 7, 1]);
    for text in ["none", "some (more 1 (more 256 end))", "some (more (suc 255) end)"] {
        assert!(computed(text).is_empty(), "{text}");
    }
}

#[test]
fn opaque_comparisons_are_refused_even_from_cache() {
    // Give the operators and carrier the same kernel names as in a Rattle check.
    let run_as = |claims, specs, clause, at, spec: &str| {
        let mut project = Project::default();
        project.add_files(&path("std"), files(&[
            ("Lib.antt", "pub mod Path\npub mod Logic\n"),
            ("Path.antt", "infix 4 ◌≡◌\nabbrev pub Path : (A : Type 0) → A → A → Type 0\nPath A a b = (i : 𝕀) → A [ i = 0 ↦ a | i = 1 ↦ b ]\nabbrev pub PathP : (A : 𝕀 → Type 0) → A 0 → A 1 → Type 0\nPathP A a b = (i : 𝕀) → A i [ i = 0 ↦ a | i = 1 ↦ b ]\nabbrev pub ◌≡◌ : {A : Type 0} → A → A → Type 0\na ≡ b = Id _ a b\n"),
            ("Logic.antt", "infix 4 ◌≢◌\nabbrev pub ◌≢◌ : {A : Type 0} → A → A → Type 0\na ≢ b = ¬ (Id _ a b)\n"),
        ]));
        project.add_files(
            &path("RattleGenerated"),
            files(&[
                ("Lib.antt", "pub mod Prelude\n"),
                (
                    "Prelude.antt",
                    "pub from std.Path use Path as StdPath, PathP, ◌≡◌
pub from std.Logic use ◌≢◌
pub from Prim.Native.Nat use suc, ℕ
pub data Opaque : Type 0 where
  opaque_value : Opaque
abbrev pub Cell : Type 0
Cell = Opaque
abbrev pub Level : Type 0 → Type 0 → Type 0
Level _ L = L
pub record Source : Type 1 where
  pub Value : Type 0
  pub Hidden : Type 0
abbrev pub source : Type 0 → Type 0 → Source
source A B = record { Value = A; Hidden = B }
pub record Indexed (s : Source) : Type 0 where
  pub id : ℕ
  pub field : s.Value
pub record Counted : Type 0 where
  pub id : ℕ
  pub count : Cell
pub data Wrap (A : Type 0) : Type 0 where
  wrap : A → Wrap A
abbrev pub Equal : {A : Type 0} → A → A → Type 0
Equal a b = b ≡ a
abbrev pub Relation : Type 0 → Type 1
Relation A = A → A → Type 0
abbrev pub Same : {A : Type 0} → Relation A
Same = Equal
abbrev pub Aliased : {A : Type 0} → Relation A
Aliased {A} a b = let B = A in Equal {A = B} a b
abbrev pub Local : {A : Type 0} → Relation A
Local {A} a b = let eq : A → A → Type 0 = ◌≡◌ {A = A} in eq a b
pub record Derived (A : Type 0) : Type 1 where
  pub is_clone : Relation A
abbrev pub by_copy : (A : Type 0) → Derived A
by_copy _ = record { is_clone = Equal }
abbrev pub Projected : {A : Type 0} → Relation A
Projected {A} a b = (by_copy A).is_clone a b
abbrev pub Property : Type 1 → Type 1
Property A = A → Type 0
abbrev pub Trivial : Property (Type 0)
Trivial A = (a b : A) → a ≡ b
abbrev pub Chooses : {R : Type 1} (value : R → Type 0) (r : R) → value r → Type 0
Chooses value r a = ◌≡◌ {A = value r} a a
pub data Formula : Type 1 where
  pure : Type 0 → Formula
abbrev pub owns : {A : Type 0} → A → Formula
owns a = pure (a ≡ a)
abbrev pub Means : Formula → Type 0
Means _ = ℕ
abbrev pub Twice : {A : Type 0} → A → A → Type 0
Twice a b = Equal a b × Equal b a
abbrev pub Related : {A : Type 0} → (A → A → Type 0) → A → A → Type 0
Related R a b = R a b
abbrev pub Chosen : (s : Source) → s.Value → s.Value → Type 0
Chosen s a b = Equal {A = s.Value} a b
pub record Recorded {A : Type 0} (a b : A) : Type 0 where
  pub same : a ≡ b
pub data Built {A : Type 0} (a b : A) : Type 0 where
  built : a ≡ b → Built a b
pub record Keep (A B : Type 0) : Type 0 where
  pub value : B
abbrev pub Kept : {A : Type 0} → ℕ → A → Type 0
Kept n _ = n ≡ n
pub SealedEqual : {A : Type 0} → A → A → Type 0
SealedEqual a b = a ≡ b
pub SealedUnfolding : {A : Type 0} → A → A → Type 0
unfolding SealedEqual
SealedUnfolding a b = SealedEqual a b
abbrev pub CallsSealed : {A : Type 0} → A → A → Type 0
CallsSealed a b = SealedEqual a b
pub SealedLevel : Type 0 → Type 0 → Type 0
SealedLevel _ L = L
pub SealedRelation : Type 0 → Type 1
SealedRelation A = A → A → Type 0
pub ViaSealedRel : {A : Type 0} → SealedRelation A
unfolding SealedRelation
ViaSealedRel a b = a ≡ b
pub CallsViaSealedRel : {A : Type 0} → A → A → Type 0
unfolding SealedRelation
CallsViaSealedRel a b = ViaSealedRel a b
abbrev pub wrap_copy : (A : Type 0) → Derived A
wrap_copy A = by_copy A
pub record Ops : Type 1 where
  pub same : {A : Type 0} → A → A → Type 0
abbrev pub ops : Ops
ops = record { same = ◌≡◌ }
abbrev pub ops_lam : Ops
ops_lam = record { same = λ {A} a b. a ≡ b }
abbrev pub Local2 : {A : Type 0} → Relation A
Local2 = let eq = ◌≡◌ in eq
pub data Bool : Type 0 where
  false : Bool
  true : Bool
abbrev pub Pick : Bool → {A : Type 0} → A → A → Type 0
Pick true a b = a ≡ b
Pick false _ _ = ℕ
abbrev pub PickBefore : {A : Type 0} → Bool → A → A → Type 0
PickBefore true a b = a ≡ b
PickBefore false _ _ = ℕ
abbrev pub Pick2 : Bool → Bool → {A : Type 0} → A → A → Type 0
Pick2 false false a b = a ≡ b
Pick2 false true _ _ = ℕ
Pick2 true false _ _ = ℕ
Pick2 true true _ _ = Bool
abbrev pub Pick2True : Bool → Bool → {A : Type 0} → A → A → Type 0
Pick2True false false _ _ = ℕ
Pick2True false true _ _ = Bool
Pick2True true false _ _ = ℕ
Pick2True true true a b = a ≡ b
abbrev pub ExtSame : {A : Type 0} → A → A → Type 0
ExtSame {A} a b = (i : 𝕀) → A [ i = 0 ↦ a | i = 1 ↦ b ]
abbrev pub EqExplicit : (A : Type 0) → A → A → Type 0
EqExplicit _ a b = a ≡ b
abbrev pub GiveEq : (((A : Type 0) → A → A → Type 0) → Type 0) → Type 0
GiveEq k = k EqExplicit
abbrev pub GiveEqNonTail : (((A : Type 0) → A → A → Type 0) → Type 0) → Type 0
GiveEqNonTail k = k EqExplicit → ℕ
abbrev pub UsesRel : {A : Type 0} → (A → A → Type 0) → Type 0
UsesRel _ = ℕ
pub data Steps : Type 0 where
  done : Steps
  step : Steps → Steps
abbrev pub SwapSame : {A B : Type 0} → Steps → A → B → Type 0
SwapSame done a _ = a ≡ a
SwapSame (step ns) a b = SwapSame ns b a
abbrev pub RecSource : (s : Source) → Steps → s.Value → Type 0
RecSource s done x = x ≡ x
RecSource s (step ns) x = RecSource s ns x
abbrev pub Grow : (s : Source) → Steps → ℕ → s.Value → Type 0
Grow s done _ x = x ≡ x
Grow s (step ns) n x = Grow s ns (suc n) x
",
                ),
            ]),
        );
        project.add_files(&path("RattleTables"), files(&[
            ("Lib.antt", "pub mod View\n"),
            ("View.antt", "from RattleGenerated.Prelude use ◌≡◌\nabbrev pub Matches : {A : Type 0} → A → A → Type 0\nMatches a b = a ≡ b\npub record Table : Type 1 where\n  pub Row : Type 0\n  pub row : Row\nabbrev pub Holds : Table → Type 0\nHolds table = table.row ≡ table.row\n"),
        ]));
        project.add_files(&path("RattleOwnership"), files(&[
            ("Lib.antt", "pub mod Reads\n"),
            ("Reads.antt", "from RattleGenerated.Prelude use ◌≡◌\nabbrev pub Agree : {A : Type 0} → A → A → Type 0\nAgree a b = a ≡ b\npub SealedAgree : {A : Type 0} → A → A → Type 0\nSealedAgree a b = a ≡ b\npub record Read : Type 1 where\n  pub Value : Type 0\n  pub value : Value\nabbrev pub Decodes : Read → Type 0\nDecodes read = read.value ≡ read.value\n"),
        ]));
        project.add_files(&path(specs), library(spec));
        let mut module = Module::default();
        module.open(path("RattleGenerated.Prelude"));
        module.open(path("RattleOwnership.Reads"));
        module.open(path("RattleTables.View"));
        module.define(
            "claim",
            Term::Universe(0),
            Term::snippet(clause, 0, at, ""),
            false,
            2,
        );
        project.add_module(&path(claims), module);
        report(project)
    };
    let run_in = |specs, clause, at, spec: &str| run_as("Claims", specs, clause, at, spec);
    let run = |clause, at, spec: &str| run_in("Rattle.app.specs", clause, at, spec);
    for clause in [
        "(x : Counted) → x.count ≡ x.count",
        "(x : Counted) → x ≢ x",
        "(x : Counted) → wrap x ≡ wrap x",
        "(x : ℕ × Cell) → x ≡ x",
        "let eq = ◌≡◌ in (x : Cell) → eq x x",
        "(x : (source Cell ℕ).Value) → x ≡ x",
        "(x : Indexed (source Cell ℕ)) → x ≡ x",
        "let A = Cell in (x : A) → x ≡ x",
        "let A = Cell in (x : A) → ◌≡◌ {A = A} x x",
        "let s = source Cell ℕ in let A = s.Value in (x : Cell) → ◌≡◌ {A = A} x x",
        // The equality is another definition's, which gets its type here.
        "(x : Cell) → Equal x x",
        "(x : Counted) → Twice x x",
        "(x : Cell) → Related Equal x x",
        "(x : Cell) → Same x x",
        "(x : Cell) → Aliased x x",
        "(x : Cell) → Local x x",
        "(x : Cell) → (by_copy Cell).is_clone x x",
        "(x : Cell) → Projected x x",
        // The program logic's too.
        // The type of a parameter can be a variable too.
        "Trivial Cell",
        "(x : Cell) → Chooses {R = Source} (λ s. s.Value) (source Cell ℕ) x",
        "(x : Cell) → Agree x x",
        "(x : Cell) → Matches x x",
        "let agree = Agree {A = Cell} in (x : Cell) → agree x x",
        "(x : Cell) → Chosen (source Cell ℕ) x x",
        "(x : Cell) → Recorded x x",
        "(x : Cell) → Built x x",
        "let same = Equal {A = Cell} in (x : Cell) → same x x",
        // Finding 3: sealed (non-abbrev) helpers and sealed type aliases.
        "(x : Cell) → SealedEqual x x",
        "(x : Cell) → SealedUnfolding x x",
        "(x : Cell) → CallsSealed x x",
        "(x : Cell) → CallsViaSealedRel x x",
        "(x : Cell) → SealedAgree x x",
        // Finding 5: record wrappers, polymorphic record fields, eta-reduced let, pattern-matching helpers.
        "(x : Cell) → (wrap_copy Cell).is_clone x x",
        "(x : Cell) → ops.same x x",
        "(x : Cell) → ops_lam.same x x",
        "(x : Cell) → Local2 x x",
        "(x : Cell) → Pick true x x",
        "(b : Bool) (x : Cell) → Pick b x x",
        "(b : Bool) (x : Cell) → PickBefore b x x",
        // Note 1: partly applied record and data relations.
        "UsesRel (Recorded {A = Cell})",
        "UsesRel (Built {A = Cell})",
        // Note 2: recursive helpers permuting type parameters.
        "(ns : Steps) (n : ℕ) (x : Cell) → SwapSame ns n x",
        "(n : ℕ) (x : Cell) → SwapSame (step done) n x",
        // Round-2 findings: two-column match, built-in Path/PathP/Id/Ext, callback receiving ◌≡◌.
        "(p q : Bool) (x : Cell) → Pick2 p q x x",
        "(p q : Bool) (x : Cell) → Pick2True p q x x",
        "(x : Cell) → Path Cell x x",
        "(x : Cell) → StdPath Cell x x",
        "(x : Cell) → PathP (λ _. Cell) x x",
        "(x : Cell) → Id Cell x x",
        "(x : Cell) → (i : 𝕀) → Cell [ i = 0 ↦ x | i = 1 ↦ x ]",
        "(x : Cell) → ExtSame x x",
        "(x : Cell) → GiveEq (λ eq. eq Cell x x)",
        "(x : Cell) → GiveEqNonTail (λ eq. eq Cell x x)",
    ] {
        for at in [3, 4] {
            let r = run(clause, at, "");
            assert!(!r.is_accepted(), "{clause}");
            assert_eq!(r.error(0).location_id(), at, "{clause}: {:?}", r.error(0));
            assert!(
                r.error(0).message().contains("containing `Opaque`"),
                "{clause}: {:?}",
                r.error(0)
            );
        }
    }
    for declaration in [
        "abbrev pub same : Cell → Cell → Type 0\nsame a b = a ≡ b",
        "from RattleOwnership.Reads use Agree\nabbrev pub same : Cell → Cell → Type 0\nsame a b = Agree a b",
        "pub record Same (a b : Cell) : Type 0 where\n  pub same : a ≡ b",
        "pub data Same (a b : Cell) : Type 0 where\n  same : a ≡ b → Same a b",
        "mod _ (a : Cell) where\n  pub same : Cell → Type 0\n  same b = a ≡ b",
        "mod specs (a : Cell) where\n\npub same : Cell → Type 0\nsame b = a ≡ b",
    ] {
        let spec = format!("from RattleGenerated.Prelude use Cell, ◌≡◌\n{declaration}\n");
        let named = run("(x : ℕ) → x ≡ x", 6, &spec);
        assert!(!named.is_accepted(), "{declaration}");
        assert_eq!(named.error(0).location_id(), FIRST_FILE);
        assert!(
            named.error(0).message().contains("containing `Opaque`"),
            "{:?}",
            named.error(0)
        );
    }
    // Named `mod X where` blocks in a `specs/` file are already rejected before elaboration.
    let in_place = run(
        "(x : ℕ) → x ≡ x",
        6,
        "from RattleGenerated.Prelude use Cell, ◌≡◌\npub mod Cells where\n  abbrev pub same : Cell → Cell → Type 0\n  same a b = a ≡ b\n",
    );
    assert!(!in_place.is_accepted());
    assert!(
        in_place.error(0).message().contains("file of its own"),
        "{:?}",
        in_place.error(0)
    );
    // Child files under `specs/` are checked with their own file locations.
    {
        let mut project = Project::default();
        project.add_files(&path("std"), files(&[
            ("Lib.antt", "pub mod Path\npub mod Logic\n"),
            ("Path.antt", "infix 4 ◌≡◌\nabbrev pub Path : (A : Type 0) → A → A → Type 0\nPath A a b = (i : 𝕀) → A [ i = 0 ↦ a | i = 1 ↦ b ]\nabbrev pub PathP : (A : 𝕀 → Type 0) → A 0 → A 1 → Type 0\nPathP A a b = (i : 𝕀) → A i [ i = 0 ↦ a | i = 1 ↦ b ]\nabbrev pub ◌≡◌ : {A : Type 0} → A → A → Type 0\na ≡ b = Id _ a b\n"),
            ("Logic.antt", "infix 4 ◌≢◌\nabbrev pub ◌≢◌ : {A : Type 0} → A → A → Type 0\na ≢ b = ¬ (Id _ a b)\n"),
        ]));
        project.add_files(&path("RattleGenerated"), files(&[
            ("Lib.antt", "pub mod Prelude\n"),
            ("Prelude.antt", "pub from std.Path use Path as StdPath, PathP, ◌≡◌\npub data Opaque : Type 0 where\n  opaque_value : Opaque\nabbrev pub Cell : Type 0\nCell = Opaque\n"),
        ]));
        project.add_files(&path("Rattle.app.specs"), files(&[
            ("Lib.antt", "pub mod Cells\n"),
            ("Cells.antt", "from RattleGenerated.Prelude use Cell, ◌≡◌\nabbrev pub same : Cell → Cell → Type 0\nsame a b = a ≡ b\n"),
        ]));
        let child = report(project);
        assert!(!child.is_accepted());
        assert_eq!(child.error(0).location_id(), FIRST_FILE + 1);
        assert!(
            child.error(0).message().contains("containing `Opaque`"),
            "{:?}",
            child.error(0)
        );
    }
    for library in [
        "Rattle.app.specs.ForTests",
        "Rattle.app.crate.impls",
        "Rattle.app.crate.impls.ForTests",
    ] {
        let spec = "from RattleGenerated.Prelude use Cell, ◌≡◌\nabbrev pub same : Cell → Cell → Type 0\nsame a b = a ≡ b\n";
        let r = run_in(library, "(x : ℕ) → x ≡ x", 6, spec);
        assert!(!r.is_accepted(), "{library}");
        assert!(
            r.error(0).message().contains("containing `Opaque`"),
            "{:?}",
            r.error(0)
        );
    }
    // The compiler's restatement of a clause can hold a trait's own claims of a type. An author's can't.
    for (claims, clause, is_accepted) in [
        ("Rattle.app.descriptions.checks", "(x : Cell) → Equal x x", true),
        ("Rattle.app.descriptions.checks", "(x : Cell) → x ≡ x", false),
        ("Rattle.app.descriptions", "(x : Cell) → Equal x x", false),
        ("Rattle.app.crate.contracts", "(x : Cell) → Equal x x", false),
        ("Rattle.descriptions.contracts", "(x : Cell) → Equal x x", false),
    ] {
        let r = run_as(claims, "Rattle.app.specs", clause, 3, "");
        assert_eq!(r.is_accepted(), is_accepted, "{claims}: {clause}");
    }
    // A type synonym can use another twice without duplicating its whole expansion.
    let mut shared = String::from("from RattleGenerated.Prelude use ℕ, ◌≡◌\n");
    shared.push_str("abbrev pub T0 : Type 0 → Type 0\nT0 A = A\n");
    for i in 0..20 {
        let next = i + 1;
        shared.push_str(&format!(
            "abbrev pub T{next} : Type 0 → Type 0\nT{next} A = T{i} A × T{i} A\n"
        ));
    }
    shared.push_str("abbrev pub same : T20 ℕ → Type 0\nsame x = x ≡ x\n");
    let r = run("(x : ℕ) → x ≡ x", 6, &shared);
    assert!(r.is_accepted(), "{:?}", r.error(0));

    for clause in [
        "(x : Counted) → x.id ≡ x.id",
        "(x : Level Cell ℕ) → x ≡ x",
        "(x : (source ℕ Cell).Value) → x ≡ x",
        "(x : Indexed (source ℕ Cell)) → x ≡ x",
        "(x : ℕ) → Equal x x",
        "(x : Cell) → Kept 1 x",
        "(x : ℕ) → Chosen (source ℕ Cell) x x",
        "(x : ℕ) → (by_copy ℕ).is_clone x x",
        "Trivial ℕ",
        "(x : ℕ) → Chooses {R = Source} (λ s. s.Value) (source ℕ Cell) x",
        "(x : ℕ) → Recorded x x",
        "(x : ℕ) → Agree x x",
        "(x : Cell) → Means (owns x)",
        // Sealed type helper that drops Cell, and valid uses of the new shapes.
        "(x : SealedLevel Cell ℕ) → x ≡ x",
        "(x : ℕ) → (wrap_copy ℕ).is_clone x x",
        "(x : ℕ) → ops.same x x",
        "(x : ℕ) → ops_lam.same x x",
        "(x : ℕ) → Local2 x x",
        "(x : Cell) → Pick false x x",
        "(b : Bool) (x : ℕ) → Pick b x x",
        "(p q : Bool) (x : ℕ) → Pick2 p q x x",
        "(p q : Bool) (x : ℕ) → Pick2True p q x x",
        "(x : ℕ) → Path ℕ x x",
        "(x : ℕ) → StdPath ℕ x x",
        "(x : ℕ) → PathP (λ _. ℕ) x x",
        "(x : ℕ) → Id ℕ x x",
        "(x : ℕ) → (i : 𝕀) → ℕ [ i = 0 ↦ x | i = 1 ↦ x ]",
        "(x : ℕ) → ExtSame x x",
        "(x : ℕ) → GiveEq (λ eq. eq ℕ x x)",
        "(x : ℕ) → GiveEqNonTail (λ eq. eq ℕ x x)",
        "(x : Keep Cell ℕ) → x ≡ x",
        "(ns : Steps) (n : ℕ) → SwapSame ns n n",
        "(ns : Steps) (n : ℕ) → RecSource (source ℕ Cell) ns n",
        "(ns : Steps) (n : ℕ) → Grow (source ℕ Cell) ns 0 n",
        // The logic's own statement about a contract.
        "(x : Cell) → Decodes (record { Value = Cell; value = x })",
        "(x : Cell) → Holds (record { Row = Cell; row = x })",
    ] {
        let r = run(clause, 5, "");
        assert!(r.is_accepted(), "{clause}: {:?}", r.error(0));
    }
}
