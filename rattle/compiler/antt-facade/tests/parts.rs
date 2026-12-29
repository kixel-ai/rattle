// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! A module that several threads build.

use antt_facade::Fields;
use antt_facade::Level;
use antt_facade::Module;

use antt_facade::Packer;
use antt_facade::Parts;
use antt_facade::Path;
use antt_facade::Project;
use antt_facade::Signature;
use antt_facade::Term;

const PARTS: u32 = 16;
const IN_A_PART: u32 = 8;

/// It takes two location ids from `first` on. Neighbors differ in their imports and signatures.
fn define(module: &mut Module, number: u32, first: u32) {
    let mut from = Path::default();
    from.push(&format!("Library{}", number % 5));
    let body = Term::apply(
        Term::global(from.clone(), "f"),
        Term::snippet("x", 0, Some(antt_facade::LocationId(first)), ""),
    );
    let own = (number % 3 != 0).then_some(antt_facade::LocationId(first + 1));

    let mut signature = Signature::above(Level::number(number % 2));
    if number == 70 {
        signature.push("m", 1, Level::number(0));
    }
    module.set_signature(signature);
    module.define(
        &format!("n{number}"),
        Term::global(from, "T"),
        body,
        false,
        own,
    );
}

fn words(module: &Module) -> [u64; 4] {
    [0, 1, 2, 3].map(|index| module.fingerprint().word(index))
}

#[test]
fn parts_make_the_module_that_one_thread_would() {
    let (mut alone, mut together) = (Module::default(), Module::default());
    for number in 0..=PARTS * IN_A_PART {
        define(&mut alone, number, 100 + 2 * number);
    }

    define(&mut together, 0, 100);
    let parts = Parts::of(&together, (PARTS * IN_A_PART) as usize);
    std::thread::scope(|scope| {
        for position in (0..PARTS).rev() {
            let parts = &parts;
            scope.spawn(move || {
                let mut part = parts.begin();
                for index in 0..IN_A_PART {
                    define(&mut part, 1 + position * IN_A_PART + index, 2 * index);
                }
                parts.finish((position * IN_A_PART) as usize, part, 2 * IN_A_PART);
            });
        }
    });
    parts.add_to(&mut together, 102);

    assert_eq!(words(&alone), words(&together));
}

/// Checks a module of `total` definitions whose parts have these positions, and one definition each.
fn is_accepted(positions: [usize; 3], total: usize) -> bool {
    let mut module = Module::default();
    let parts = Parts::of(&module, total);
    for (number, position) in positions.into_iter().enumerate() {
        let [ty, body] = ["Type 1", "Type 0"].map(|it| Term::snippet(it, 0, None, ""));
        let mut part = parts.begin();
        part.define(&format!("n{number}"), ty, body, false, None);
        parts.finish(position, part, 0);
    }
    parts.add_to(&mut module, 0);

    let (mut project, mut path) = (Project::for_rattle(), Path::default());
    path.push("Host");
    project.add_module(&path, module);

    let cache = std::env::temp_dir().join(format!("antt-facade-parts-{}", std::process::id()));
    antt_facade::check(project, cache.to_str().unwrap(), 1).is_accepted()
}

#[test]
fn rejects_a_repeated_or_missing_part() {
    assert!(is_accepted([2, 0, 1], 3));
    assert!(!is_accepted([0, 1, 1], 3));
    assert!(!is_accepted([0, 1, 3], 3));
    assert!(!is_accepted([1, 2, 3], 3));
    assert!(!is_accepted([0, 1, 2], 4));
}

#[test]
fn nodes_that_are_sent_make_the_term_that_they_spell() {
    let from = || {
        let mut path = Path::default();
        path.push("Library");
        path.push("Inner");
        path
    };
    let fields = |a: Term, b: Term| {
        let mut fields = Fields::default();
        fields.push("a", a);
        fields.push("", b);
        fields
    };
    let x = || Term::variable("x");

    let binders = Term::lambda("x", Term::pi("x", x(), Term::instance_pi("x", x(), x())));
    let lets = Term::let_in(
        "x",
        Term::Local(antt_facade::LevelIdx(1)),
        Term::let_instance(Term::Innermost(antt_facade::DeBruijnIdx(1)), x()),
    );
    let pairs = Term::pair(Term::number(0, 1), Term::or_else(Term::number(1, 0), x()));
    let records = Term::Record(fields(
        Term::RecordType(fields(binders, lets)),
        Term::Telescope(fields(pairs, Term::project(x(), "x"))),
    ));
    let declarations = Term::Data(fields(Term::Declared(fields(x(), x())), Term::opened(x())));
    let calls = Term::tactic(
        "x",
        fields(Term::cases(from(), fields(x(), x())), declarations),
    );
    let mut whole = Module::default();
    whole.define(
        "it",
        Term::global(from(), "x"),
        Term::apply(records, calls),
        false,
        Some(antt_facade::LocationId(0)),
    );

    let mut sent = Module::default();
    let mut terms = Packer::of(&sent);
    let spell = |terms: &mut Packer, all: &[&str]| all.iter().for_each(|it| terms.push_word(it));
    spell(&mut terms, &["Library", "Inner"]);
    terms.global("x");
    terms.finish().unwrap();

    terms.apply();
    spell(&mut terms, &["a", ""]);
    terms.record();
    spell(&mut terms, &["a", ""]);
    terms.record_type();
    terms.lambda("x");
    terms.pi("x");
    terms.variable("x");
    terms.instance_pi("x");
    terms.variable("x");
    terms.variable("x");
    terms.let_in("x");
    terms.local(1);
    terms.let_instance();
    terms.innermost(1);
    terms.variable("x");
    spell(&mut terms, &["a", ""]);
    terms.telescope();
    terms.pair();
    terms.number(0, 1);
    terms.or_else();
    terms.number(1, 0);
    terms.variable("x");
    terms.project("x");
    terms.variable("x");

    spell(&mut terms, &["a", ""]);
    terms.tactic("x");
    spell(&mut terms, &["Library", "Inner", "a", ""]);
    terms.cases(2);
    terms.variable("x");
    terms.variable("x");
    spell(&mut terms, &["a", ""]);
    terms.data();
    spell(&mut terms, &["a", ""]);
    terms.declared();
    terms.variable("x");
    terms.variable("x");
    terms.opened();
    terms.variable("x");
    terms.finish().unwrap();
    sent.define_sent("it", &mut terms, false, Some(antt_facade::LocationId(0)));

    assert_eq!(words(&whole), words(&sent));
}

/// The definition is `it : Type 1 = Type 0`, but for what `stray` sends before its terms and after each.
fn is_accepted_with(step: &str, stray: impl Fn(&mut Packer, u32)) -> bool {
    let mut module = Module::default();
    let mut terms = Packer::of(&module);
    stray(&mut terms, 0);
    for level in [1, 0] {
        terms.push(Term::Universe(level));
        stray(&mut terms, 2 - level);
        terms.finish_for_host();
    }
    module.define_sent("it", &mut terms, false, Some(antt_facade::LocationId(0)));

    let (mut project, mut path) = (Project::for_rattle(), Path::default());
    path.push("Own");
    project.add_module(&path, module);
    let cache = std::env::temp_dir().join(format!("antt-facade-{}-{step}", std::process::id()));
    antt_facade::check(project, cache.to_str().unwrap(), 1).is_accepted()
}

#[test]
fn stray_words_and_terms_are_refused() {
    assert!(is_accepted_with("no-stray", |_, _| {}));
    for place in 0..3 {
        let word =
            |terms: &mut Packer, at| (at == place).then(|| terms.push_word("a")).unwrap_or(());
        assert!(!is_accepted_with("stray-word", word));
    }
    let term = |terms: &mut Packer, at| {
        if at == 0 {
            terms.variable("x");
            terms.finish().unwrap();
        }
    };
    assert!(!is_accepted_with("stray-term", term));
}

#[test]
fn refuses_invalid_prefixes_before_publishing_a_term() {
    use antt_facade::PackError;
    let module = Module::default();
    for (step, error) in [
        (0, PackError::Arity),
        (1, PackError::Arity),
        (2, PackError::Arity),
        (3, PackError::MissingNode),
        (4, PackError::StrayWords),
        (5, PackError::IndexOverflow),
    ] {
        let mut terms = Packer::of(&module);
        match step {
            0 => {}
            1 => terms.apply(),
            2 => {
                terms.local(0);
                terms.local(1);
            }
            3 => terms.push(Term::Missing),
            4 => {
                terms.push_word("x");
                terms.apply();
            }
            _ => terms.innermost(usize::MAX),
        }
        assert_eq!(terms.finish(), Err(error));
    }
}

#[test]
fn rejects_an_overflowing_part_location() {
    let mut module = Module::default();
    let parts = Parts::of(&module, 1);
    let mut part = parts.begin();
    part.define(
        "it",
        Term::Universe(1),
        Term::Universe(0),
        false,
        Some(antt_facade::LocationId(u32::MAX)),
    );
    parts.finish(0, part, 1);
    parts.add_to(&mut module, 1);
    let mut project = Project::default();
    let mut path = Path::default();
    path.push("Own");
    project.add_module(&path, module);
    let report = antt_facade::check(project, "", 1);
    assert!(report.error(0).message().contains("overflow"));
}
