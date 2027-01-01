// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! The print of a group whose bare tactic arguments pass levels of the group's own, or of a block around it: a `use` line in a block gives them (`print::OfAGroup`).

use super::applied_modules::{BASE, OWN, printed};
use super::{leaves, nm};
use crate::ast::Passes;
use crate::build::{Argument, Bind, Level, Lhs, Module, Node};
use crate::fmt::FmtScope;
use crate::hash::Map;
use crate::names::{NameRef, NameTable};
use crate::plugin::{
    Bracket, BuiltModule, Filling, Plugin, PluginModule, Plugins, Refusal, Scope, Stretch,
    WithPlugins,
};
use crate::print::Printed;
use crate::session::{CheckOptions, Child, MemoryModules, Status, print_modules};
use crate::span::Span;
use antt_terms::level::LevelParam;
use std::sync::Arc;

/// At other levels than it takes: no line leads from it to the lemma at its own level.
pub(super) const ABOVE: &str = "mod Above {k} where\npub from lib.Own {k + 1} use count-zero\n";

/// A module that takes a term, and one that passes its items on at a level of its own.
pub(super) const FOR: &str = "from lib.Base use ℕ, zero, ◌≡◌, refl\nmod For {k} (A : Type k) where\n\npub same : zero ≡ zero\nsame = refl\n\npub record R : Type 0 where\n  pub n : ℕ\n";
pub(super) const KEPT: &str = "mod Kept {k} where\npub from lib.For (Type k) use same, R\n";

const READS: [&str; 4] = [
    "L.Kept.{same}",
    "L.Own.{count, count-zero, some}",
    "L.Base.{zero, ◌≡◌, refl, Some}",
    "L.Above.{count-zero}",
];

/// A definition: its name; its own levels; and what it proves, by the numbers of the level parameters at which its type and its proof take `count`.
struct Def {
    name: &'static str,
    own: &'static [&'static str],
    at: &'static [u32],
}

const fn def(name: &'static str, own: &'static [&'static str], at: &'static [u32]) -> Def {
    Def { name, own, at }
}

/// Those outside any block, and those in `mod _ {a} where`.
const PROVED: [&[Def]; 2] = [
    &[
        def("one", &["l"], &[0]),
        def("two", &["m"], &[0]),
        def("second", &["k", "l"], &[1]),
        def("first", &["k", "l"], &[0]),
        def("both", &["k", "l"], &[0, 1]),
    ],
    &[
        def("inner", &["l"], &[1]),
        def("outer", &[], &[0]),
        def("again", &["l"], &[0]),
        def("nested", &["l"], &[0, 1]),
        def("after", &["l"], &[1]),
    ],
];

/// A plug-in that builds `H.Proves`, all of [`PROVED`], a data type, a use of an instance, and what cites them; `H.Line`, the second half of [`PROVED`] under a `mod … where` line; and groups that no line
/// mends, in `H.Lacks` and `H.Calls`.
struct Host;

fn passes(param: u32) -> Passes {
    let level = antt_terms::level::Level::param(LevelParam(param), 0);
    Passes::new(vec![Some(level)])
}

impl Host {
    fn proves<'t>(
        m: &mut Filling<'_, 't>,
        names: &mut NameTable<'_, 't>,
        (def, around): (&Def, Option<(NameRef<'t>, &Module<'t>)>),
    ) -> Result<crate::ast::GlobalId, Refusal> {
        let at = m.stretch(0);
        let mut levels = Vec::from_iter(around.iter().map(|it| it.0));
        for level in def.own {
            levels.push(names.given(&nm(level), "the host", at)?);
        }
        let blocks = Vec::from_iter(around.iter().map(|it| it.1));
        let mut g = m.builder().group(&levels, &blocks);
        let [count, lemma] = ["count", "count-zero"].map(|it| m.named("L.Own", &nm(it))[0].global);
        let [zero, is] = ["zero", "◌≡◌"].map(|it| m.named("L.Base", &nm(it))[0].global);
        let mut each = |param: &u32| {
            let (is, count, zero) = (
                g.global(is, at),
                g.global_at(count, passes(*param), at),
                g.constructor_ref(vec![zero], at),
            );
            let is = g.app(is, Argument::Explicit(count), at);
            g.app(is, Argument::Explicit(zero), at)
        };
        let mut types = Vec::from_iter(def.at.iter().map(&mut each));
        let ty = match types.len() {
            1 => types.remove(0),
            _ => {
                let parts = types.into_iter().map(|ty| component(ty, at));
                g.times(parts.collect(), at)
            }
        };
        let lemmas = Vec::from_iter((def.at.iter()).map(|it| g.global_at(lemma, passes(*it), at)));
        let body = search(m, &mut g, lemmas);
        g.clause(Lhs::Alias, body, Vec::new(), at);
        let f = names.given(&nm(def.name), "the host", at)?;
        let out = m.submit(names, &g.function(f, ty).expect("closes"));
        assert!(out.refused.is_none(), "{:?}", out.refused);
        Ok(out.minted[0].1)
    }

    /// `data D {l}`, whose constructor's type holds two calls of a tactic, `D0 = D {0}`, and `inst {l}`, which a search finds by an instance.
    fn a_data_type_and_an_instance<'t>(
        m: &mut Filling<'_, 't>,
        names: &mut NameTable<'_, 't>,
    ) -> Result<(), Refusal> {
        let at = m.stretch(0);
        let [count, lemma, some] =
            ["count", "count-zero", "some"].map(|it| m.named("L.Own", &nm(it))[0].global);
        let [zero, is, class] =
            ["zero", "◌≡◌", "Some"].map(|it| m.named("L.Base", &nm(it))[0].global);
        let level = names.given(&nm("l"), "the host", at)?;
        let [d, c, d0, inst, a, makes] = ["D", "c", "D0", "inst", "A", "makes"]
            .map(|it| names.given(&nm(it), "the host", at).expect("a name"));
        let mut g = m.builder().group(&[level], &[]);
        let (eq, n, z) = (
            g.global(is, at),
            g.global_at(count, passes(0), at),
            g.constructor_ref(vec![zero], at),
        );
        let eq = g.app(eq, Argument::Explicit(n), at);
        let eq = g.app(eq, Argument::Explicit(z), at);
        let paths = g.global(is, at);
        let mut paths = g.app(paths, Argument::Named(a, eq), at);
        for _ in 0..2 {
            let lemma = g.global_at(lemma, passes(0), at);
            let found = search(m, &mut g, vec![lemma]);
            paths = g.app(paths, Argument::Explicit(found), at);
        }
        let own = g.sibling(d, at);
        let con = g.pi(vec![component(paths, at)], own, at);
        g.constructor_decl(&[c], con);
        let sort = g.universe(Level::num(0), at);
        let out = m.submit(names, &g.data(d, Vec::new(), sort).expect("closes"));
        assert!(out.refused.is_none(), "{:?}", out.refused);
        let [of, con] = [d, c].map(|name| {
            out.minted
                .iter()
                .find(|it| it.0 == name)
                .expect("its row")
                .1
        });

        // (another group in a block of its own, which calls the constructor)
        let mut g = m.builder().group(&[level], &[]);
        let refl = m.named("L.Base", &nm("refl"))[0].global;
        let (con, refl) = (g.constructor_ref(vec![con], at), g.global(refl, at));
        let made = g.app(con, Argument::Explicit(refl), at);
        let lemma = g.global_at(lemma, passes(0), at);
        let found = search(m, &mut g, vec![lemma]);
        let body = g.tuple(vec![made, found], at);
        g.clause(Lhs::Alias, body, Vec::new(), at);
        let it = g.global(of, at);
        let it = g.app(it, Argument::Levels(vec![Level::param(0)]), at);
        let (is, n, z) = (
            g.global(is, at),
            g.global_at(count, passes(0), at),
            g.constructor_ref(vec![zero], at),
        );
        let eq = g.app(is, Argument::Explicit(n), at);
        let eq = g.app(eq, Argument::Explicit(z), at);
        let ty = g.times(vec![component(it, at), component(eq, at)], at);
        let out = m.submit(names, &g.function(makes, ty).expect("closes"));
        assert!(out.refused.is_none(), "{:?}", out.refused);

        let mut g = m.builder().group(&[], &[]);
        let it = g.global(of, at);
        let it = g.app(it, Argument::Levels(vec![Level::num(0)]), at);
        g.clause(Lhs::Alias, it, Vec::new(), at);
        let sort = g.universe(Level::num(0), at);
        let out = m.submit(names, &g.function(d0, sort).expect("closes"));
        assert!(out.refused.is_none(), "{:?}", out.refused);

        let mut g = m.builder().group(&[level], &[]);
        let some = g.global_at(some, passes(0), at);
        let found = search(m, &mut g, vec![some]);
        g.clause(Lhs::Alias, found, Vec::new(), at);
        let class = g.global(class, at);
        let out = m.submit(names, &g.function(inst, class).expect("closes"));
        assert!(out.refused.is_none(), "{:?}", out.refused);
        Ok(())
    }

    /// `name {own} : zero ≡ zero`, by `search` with what `list` makes.
    fn is_refl<'t>(
        m: &mut Filling<'_, 't>,
        names: &mut NameTable<'_, 't>,
        name: &str,
        list: &dyn Fn(&mut crate::build::Group<'t>, NameRef<'t>, Span) -> Vec<Node>,
    ) -> Result<crate::session::entry::Built<'t>, Refusal> {
        let at = m.stretch(0);
        let level = names.given(&nm("l"), "the host", at)?;
        let f = names.given(&nm(name), "the host", at)?;
        let mut g = m.builder().group(&[level], &[]);
        let [zero, is] = ["zero", "◌≡◌"].map(|it| m.named("L.Base", &nm(it))[0].global);
        let mut ty = g.global(is, at);
        for _ in 0..2 {
            let zero = g.constructor_ref(vec![zero], at);
            ty = g.app(ty, Argument::Explicit(zero), at);
        }
        let list = list(&mut g, f, at);
        let body = search(m, &mut g, list);
        g.clause(Lhs::Alias, body, Vec::new(), at);
        Ok(g.function(f, ty).expect("closes"))
    }
}

/// An unnamed component of a product.
fn component<'t>(ty: Node, marker: Span) -> Bind<'t> {
    let kind = crate::ast::BinderKind::Explicit;
    Bind::Domain { kind, ty, marker }
}

/// `search e`, or `search (e, e')`.
fn search<'t>(m: &Filling<'_, 't>, g: &mut crate::build::Group<'t>, mut list: Vec<Node>) -> Node {
    let at = m.stretch(0);
    let list = match list.len() {
        1 => list.remove(0),
        _ => g.tuple(list, at),
    };
    g.tactic(m.prelude().named("search")[0].global, 0, at, vec![list], at)
}

impl Plugin for Host {
    fn root(&self) -> &str {
        "H"
    }
    fn describe(&self) -> String {
        "a host of levels".into()
    }
    fn children(&self, name: &str) -> Option<Vec<Child>> {
        Some(Child::among(
            "H.Proves H.Line H.Lacks H.Calls".split(' '),
            name,
        ))
    }
    fn module(&self, name: &str) -> Result<PluginModule, String> {
        let reads = match name {
            "H.Proves" | "H.Line" | "H.Calls" => &READS[..3],
            _ => &READS[2..],
        };
        let built = BuiltModule {
            stretches: vec![Stretch::at_the_margin("zero", crate::span::Handle(0))],
            reads: leaves(reads),
            ..BuiltModule::default()
        };
        Ok(PluginModule::new(Some(built), Vec::new(), name))
    }
    fn build(&self, _: &Bracket<'_>, _: &mut Scope<'_, '_, '_>) -> Result<Node, Refusal> {
        unreachable!("no module has syntax")
    }
    fn format(&self, _: &Bracket<'_>, _: &mut FmtScope<'_>) -> Result<String, Refusal> {
        unreachable!("no module has syntax")
    }
    fn fill<'t>(
        &self,
        name: &str,
        mut m: Filling<'_, 't>,
        mut names: NameTable<'_, 't>,
    ) -> Result<(), Refusal> {
        let (m, names) = (&mut m, &mut names);
        let at = m.stretch(0);
        if name == "H.Lacks" {
            let lemma = m.named("L.Above", &nm("count-zero"))[0].global;
            let bare = |g: &mut crate::build::Group<'t>, _: NameRef<'t>, at: Span| {
                vec![g.global_at(lemma, passes(0), at)]
            };
            // (no import leads to the lemma at that level)
            let no_line = Host::is_refl(m, names, "no-line", &bare)?;
            m.submit(names, &no_line);
            return Ok(());
        }
        if name == "H.Calls" {
            let lemma = m.named("L.Own", &nm("count-zero"))[0].global;
            // (in a block that binds its level, its call of itself would be given one level too many)
            let itself = Host::is_refl(m, names, "itself", &|g, f, at| {
                let own = g.sibling(f, at);
                let own = g.app(own, Argument::Levels(vec![Level::param(0)]), at);
                vec![g.global_at(lemma, passes(0), at), own]
            })?;
            m.submit(names, &itself);
            // (the members of a `mutual` block have levels each for itself)
            let mut member = |name| {
                let lemma = |g: &mut crate::build::Group<'t>, _: NameRef<'t>, at: Span| {
                    vec![g.global_at(lemma, passes(0), at)]
                };
                Host::is_refl(m, names, name, &lemma)
            };
            let members = vec![member("x")?, member("y")?];
            let both = crate::build::mutual(&[], members, false).expect("closes");
            m.submit(names, &both);
            return Ok(());
        }
        if name == "H.Line" {
            let level = names.given(&nm("a"), "the host", at)?;
            let header = m.builder().module_line(&[level]);
            let block = header.module_header(Vec::new(), at).expect("closes");
            for def in PROVED[1] {
                Host::proves(m, names, (def, Some((level, &block))))?;
            }
            return Ok(());
        }
        Host::a_data_type_and_an_instance(m, names)?;
        // (an import passes a level of the group's and then a term)
        let same = m.named("L.Kept", &nm("same"))[0];
        let (same, at_its_level) = (same.global, same.passes.at((1, 0), &passes(0)));
        assert_eq!(at_its_level.steps().len(), 2);
        let terms = Host::is_refl(m, names, "terms", &|g, _, at| {
            vec![g.global_at(same, at_its_level.clone(), at)]
        })?;
        assert!(m.submit(names, &terms).refused.is_none());
        let mut cited = Vec::new();
        for def in PROVED[0] {
            cited.push(Host::proves(m, names, (def, None))?);
        }
        let level = names.given(&nm("a"), "the host", at)?;
        let header = m.builder().module_group(&[level]);
        let block = header.module_header(Vec::new(), at).expect("closes");
        for def in PROVED[1] {
            cited.push(Host::proves(m, names, (def, Some((level, &block))))?);
        }
        // (from outside, each takes all of its levels in their order)
        for (k, def) in PROVED.iter().copied().flatten().enumerate() {
            let in_the_block = usize::from(k >= PROVED[0].len());
            let mut g = m.builder().group(&[], &[]);
            let f = g.global(cited[k], at);
            let given = (0..def.own.len() + in_the_block).map(|k| Level::num(k as u32));
            let body = g.app(f, Argument::Levels(given.collect()), at);
            let (count, zero, is) = (
                m.named("L.Own", &nm("count"))[0].global,
                m.named("L.Base", &nm("zero"))[0].global,
                m.named("L.Base", &nm("◌≡◌"))[0].global,
            );
            let mut each = |param: &u32| {
                let level =
                    antt_terms::level::Level::from_summands((*param).into(), &[]).expect("small");
                let (is, zero) = (g.global(is, at), g.constructor_ref(vec![zero], at));
                let count = g.global_at(count, Passes::new(vec![Some(level)]), at);
                let is = g.app(is, Argument::Explicit(count), at);
                g.app(is, Argument::Explicit(zero), at)
            };
            let mut types = Vec::from_iter(def.at.iter().map(&mut each));
            let ty = match types.len() {
                1 => types.remove(0),
                _ => {
                    let parts = types.into_iter().map(|ty| component(ty, at));
                    g.times(parts.collect(), at)
                }
            };
            g.clause(Lhs::Alias, body, Vec::new(), at);
            let f = names.given(&nm(&format!("cites-{}", def.name)), "the host", at)?;
            let out = m.submit(names, &g.function(f, ty).expect("closes"));
            assert!(out.refused.is_none(), "{:?}", out.refused);
        }
        Ok(())
    }
}

/// The print of `module`, one of [`Host`]'s, and whether each of its declarations is admitted.
fn print_of(module: &'static str) -> (Printed, Vec<(String, bool)>) {
    antt_terms::with_large_stack(move |stack| {
        let in_l = |text: &str| text.replace("lib.", "L.");
        let files = [
            (
                "L",
                "pub mod Base\npub mod Own\npub mod Above\npub mod For\npub mod Kept\n".to_string(),
            ),
            ("L.Base", in_l(BASE)),
            ("L.Own", in_l(OWN)),
            ("L.Above", in_l(ABOVE)),
            ("L.For", in_l(FOR)),
            ("L.Kept", in_l(KEPT)),
        ];
        let texts = MemoryModules(Map::from_iter(files.map(|(n, t)| (n.to_string(), t))));
        let plugins = Plugins::new(vec![Arc::new(Host)]).expect("one");
        let mut resolve = WithPlugins::new(Box::new(texts), plugins).expect("roots");
        let roots = [module.to_string()];
        let mut c = print_modules(&roots, &mut resolve, CheckOptions::on(stack)).expect("opens");
        let root = c.checked.module(module).expect("the root");
        assert!(root.stopped.is_none(), "{root:?}");
        let decls = (root.decls.iter()).map(|d| (d.name.clone(), d.status == Status::Admitted));
        let decls = decls.collect();
        (c.prints.remove(0).1, decls)
    })
}

/// Checks that the print of `module` holds `parts`, in their order, and reads back.
#[track_caller]
fn prints_and_reads_back(module: &'static str, parts: &[&str]) {
    let (print, decls) = print_of(module);
    assert!(decls.iter().all(|d| d.1), "{decls:?}");
    let mut rest = &print.text[..];
    for part in parts {
        let at = rest.find(part);
        let at = at.unwrap_or_else(|| panic!("{part} in its place in {}", print.text));
        rest = &rest[at + part.len()..];
    }
    assert!(!print.incomplete, "{}", print.text);
    assert_eq!(print.read_otherwise, []);
    // (as a text it is admitted, and its groups, which stand in those blocks now, print as it does)
    let own = module.replace("H.", "mod ") + " ";
    let text = print.text.replace("L.", "lib.").replace(&own, "mod Use ");
    let again = printed(&text);
    let less_comments = |text: &str| {
        let lines = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"));
        Vec::from_iter(lines.map(str::to_string))
    };
    assert_eq!(less_comments(&again), less_comments(&text));
}

#[test]
fn a_group_gets_its_lines_in_a_block_and_reads_back() {
    const OWN_BLOCK: &str = "-- the `mod _` block below and its `use` lines are this print's own: the module states neither\n";
    prints_and_reads_back(
        "H.Proves",
        &[
            &format!(
                "{OWN_BLOCK}mod _ {{l}} where\n  from L.Own {{l}} use count-zero\n\n  pub data D : "
            ),
            // (the block of the data type has closed)
            "  makes = (c Base.refl, search count-zero)\n",
            "\nmod _ {l} where\n  use L.Own {l}\n",
            " inst : ",
            "search Own.some",
            "\nmod _ {l} where\n  from L.Kept {l} use same\n",
            "  terms = search same\n",
            // the group's own level; and two groups with one name at levels of their own
            &format!("{OWN_BLOCK}mod _ {{l}} where\n  from L.Own {{l}} use count-zero\n\n  "),
            "\n  one = search count-zero\n",
            "\nmod _ {m} where\n  from L.Own {m} use count-zero\n",
            "\n  two = search count-zero\n",
            // as many of its levels as the line names, and those before them
            "\nmod _ {k l} where\n  from L.Own {l} use count-zero\n",
            "\nmod _ {k} where\n  from L.Own {k} use count-zero\n",
            "first {l} : ",
            "\nmod _ {k l} where\n  from L.Own {k} use count-zero\n  from L.Own {l} use count-zero as count-zero'\n",
            "both = search (count-zero, count-zero')\n",
            // in a block that was built: in a block of its own there, or beside the group
            &format!(
                "\nmod _ {{a}} where\n  {OWN_BLOCK}  mod _ {{l}} where\n    from L.Own {{l}} use count-zero\n"
            ),
            "    inner = search count-zero\n",
            "\n  from L.Own {a} use count-zero as count-zero'\n",
            "  outer = search count-zero'\n",
            "  again = search count-zero'\n",
            "\n  mod _ {l} where\n    from L.Own {l} use count-zero\n",
            "    nested = search (count-zero', count-zero)\n",
            "    after = search count-zero\n",
            "cites-first = first {0, 1}\n",
            "cites-after = after {0, 1}\n",
        ],
    );
}

#[test]
fn a_group_under_the_modules_line_gets_a_block_for_its_own_levels() {
    prints_and_reads_back(
        "H.Line",
        &[
            "mod Line {a} where\n-- the `use` lines below are this print's own: the module states none of them\nfrom L.Own {a} use count-zero\n",
            "\nmod _ {l} where\n  from L.Own {l} use count-zero as count-zero'\n",
            "  inner = search count-zero'\n",
            "\nouter = search count-zero\n",
            "  nested = search (count-zero, count-zero')\n",
        ],
    );
}

#[test]
fn a_group_that_no_line_mends_is_left_out() {
    for (module, names) in [
        ("H.Lacks", &["no-line"][..]),
        ("H.Calls", &["itself", "(mutual)"]),
    ] {
        let (print, _) = print_of(module);
        assert!(print.incomplete, "{}", print.text);
        for name in names {
            let said = format!(
                "-- `{name}` is left out of this print (no verdict changes): it uses `count-zero` at arguments for its module, and no `use` line of this print gives them here\n"
            );
            assert!(print.text.contains(&said), "{said} in {}", print.text);
        }
        assert!(!print.text.contains("mod _"), "{}", print.text);
    }
}
