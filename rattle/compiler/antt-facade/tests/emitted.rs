// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! A project that is emitted as texts, as antt's own command line reads it.

use antt_facade::Fields;
use antt_facade::Files;
use antt_facade::Level;
use antt_facade::Module;
use antt_facade::Path;
use antt_facade::Project;
use antt_facade::Signature;
use antt_facade::Term;

fn path(names: &[&str]) -> Path {
    let mut path = Path::default();
    names.iter().for_each(|name| path.push(name));
    path
}

fn own(item: &str) -> Term {
    Term::global(path(&["Own"]), item)
}

/// Has definitions that take no level, some that take one, one with a bound and one with a further level.
fn of_every_level() -> Module {
    let sort = || Term::UniverseAboveLevel(0);
    let text = |text: &str, id| Term::snippet(text, 0, id, "l");
    let mut module = Module::default();
    module.take_level();

    let mut signature = Signature::default();
    signature.allow_empty();
    module.set_signature(signature);
    let mut constructors = Fields::default();
    constructors.push("End", own("Chain"));
    constructors.push("Link", Term::pi("_", own("Chain"), own("Chain")));
    module.define("Chain", Term::Universe(0), Term::Data(constructors), false, 1);
    let mut cases = Fields::default();
    cases.push("End", own("End"));
    cases.push("Link", Term::lambda("rest", Term::variable("rest")));
    let ty = Term::pi("_", own("Chain"), own("Chain"));
    module.define("tail", ty, Term::cases(path(&["Own"]), cases), false, 2);

    module.set_signature(Signature::default());
    module.define("Free", sort(), text("Unit {l}", 3), false, 3);
    module.define("Function", sort(), Term::pi("_", own("Chain"), own("Free")), false, 4);

    module.set_signature(Signature::above(Level::number(1)));
    module.define("Bound", sort(), text("Type 0 × Unit {l}", 5), false, 5);

    let mut least = Level::default();
    least.raise_to_further(0, 1);
    let mut signature = Signature::above(least);
    signature.push("m", 7, Level::default());
    module.set_signature(signature);
    module.define("Further", sort(), text("Type m × Unit {l}", 6), false, 6);
    module
}

/// Has `Kept`, among so many others that an interface holds them in layers.
fn of_many() -> Module {
    let mut module = Module::default();
    module.take_level();
    for index in 0..600 {
        module.define(&format!("other{index}"), Term::Universe(1), Term::Universe(0), false, index);
    }
    module.define("Kept", Term::Universe(1), Term::Universe(0), false, 600);
    module
}

// antt's command line is the entry point of a process, so this is the file's only test.
#[test]
fn a_module_of_every_level_is_emitted_as_a_project_that_antt_accepts() {
    let folder = std::env::temp_dir().join(format!("antt-facade-{}-emitted", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let cache = |name: &str| folder.join(name).to_str().unwrap().to_string();

    let below = path(&["Many"]);
    let mut project = Project::default();
    project.add_module(&below, of_many());
    project.export(&below);
    let report = antt_facade::check(project, &cache("cache-of-many"), 2);
    let interface = report.interface().to_vec();
    assert!(String::from_utf8_lossy(&interface).contains("Many-'.piece'"));

    let text = "mod User {𝓁} where\nfrom Own {𝓁} use Function\nfrom Own use Chain, End, tail\n\
                from Many {𝓁} use Kept\nkept : Type 1\nkept = Kept\n\
                end : Chain\nend = tail End\nB : Type 𝓁\nB = Function\n";
    let source = folder.join("Lib.antt");
    std::fs::write(&source, text).unwrap();

    let mut project = Project::default();
    project.add_interface(&interface);
    project.add_module(&path(&["Own"]), of_every_level());
    let mut files = Files::default();
    files.add_source("Lib.antt", text, 1000, source.to_str().unwrap());
    project.add_files(&path(&["User"]), files);
    let emitted = folder.join("texts");
    project.emit_antt(emitted.to_str().unwrap());

    let report = antt_facade::check(project, &cache("cache"), 2);
    assert!(report.is_accepted(), "{:?}", report.error(0));
    let status = antt_facade::tools(&format!("check\0{}\0--interfaces", emitted.to_str().unwrap()));
    assert_eq!(status, 0);
    std::fs::remove_dir_all(folder).unwrap();
}
