// SPDX-License-Identifier: Apache-2.0

//! An equality in a contract compares mathematical values. A value containing Opaque drops
//! information which a reader could reasonably take the equality to guarantee.

use std::collections::BTreeMap;
use std::collections::HashSet;
use std::sync::Arc;

use antt_terms::Globals;
use antt_terms::globals::DataName;
use antt_terms::globals::Def;
use antt_terms::globals::DefBody;
use antt_terms::syntax::Fields;
use antt_terms::syntax::Name;
use antt_terms::syntax::Tm;
use antt_terms::syntax::TmId;

use crate::handles::Handles;
use crate::library::Library;
use crate::library::Source;
use crate::project::JOINER;
use crate::report::Error;
use crate::report::NO_LOCATION;

const OPAQUE: &str = "RattleGenerated.Prelude.Opaque";
const MESSAGE: &str = "a contract can't use `≡` or `≢` on a type containing `Opaque`. Compare only the observable fields";

fn specs(library: &Library) -> bool {
    matches!(library.source, Source::Files(_))
        && library
            .name
            .rsplit_once(JOINER)
            .is_some_and(|(_, leaf)| leaf == "specs")
}

/// Keep the kernel terms of these definitions even on a cache hit. Generated goals and proofs
/// have their own internal uses of equality. Only an author's clauses need this check.
pub(super) fn authored(libraries: &[Library]) -> bool {
    libraries.iter().any(specs)
        || libraries
            .iter()
            .flat_map(|l| l.generated().into_values())
            .any(|m| {
                m.definitions
                    .iter()
                    .any(|d| d.snippet_ids().next().is_some())
            })
}

pub(super) fn check(g: &Globals, libraries: &[Arc<Library>], handles: &Handles) -> Vec<Error> {
    let mut check = Check {
        g,
        clear: HashSet::new(),
    };
    let mut errors = Vec::new();
    // Check named specification functions when their defining crate is checked. Later
    // interfaces may intentionally carry only a statement, without the proof behind it.
    let files: BTreeMap<_, _> = libraries
        .iter()
        .filter(|l| specs(l))
        .flat_map(|l| l.files())
        .collect();
    if !files.is_empty() {
        // Nominal declarations have their own tables. Check their fields as well as functions.
        let names = g
            .defs()
            .iter()
            .flatten()
            .filter(|d| !matches!(d.body, DefBody::Symbol(_)))
            .map(|d| &*d.name)
            .chain(g.records().iter().flatten().map(|r| &*r.name))
            .chain(
                g.datas()
                    .iter()
                    .flatten()
                    .flat_map(|d| d.sorts.iter().map(|s| &*s.name)),
            );
        let mut definitions = BTreeMap::new();
        for name in names {
            if let Some((module, _)) = name.rsplit_once('.')
                && let Some(file) = files.get(module)
            {
                definitions.insert(name, file.location_id);
            }
        }
        for (name, location) in definitions {
            let message = match check.definition(name) {
                Some(false) => continue,
                Some(true) => format!("in `{name}`: {MESSAGE}"),
                None => format!("couldn't check the equality types in `{name}`"),
            };
            errors.push(Error::in_file(location, 0..0, &message));
        }
    }
    let generated = libraries.iter().flat_map(|l| l.generated());
    for (module, generated) in generated {
        for d in &generated.definitions {
            let Some(first) = d.snippet_ids().next() else {
                continue;
            };
            let name = format!("{module}.{}", d.name);
            let location = handles
                .written_in(d.location_id)
                .unwrap_or_else(|| handles.location_id(first));
            let message = match check.definition(&name) {
                Some(false) => continue,
                Some(true) => MESSAGE.to_string(),
                None => format!("couldn't check the equality types in `{}`", d.name),
            };
            let message = if location == NO_LOCATION {
                format!("in `{}`: {message}", d.name)
            } else {
                message
            };
            errors.push(Error::in_file(location, 0..0, &message));
        }
    }
    errors
}

/// A term together with the local definitions its free variables can name. The kernel uses
/// de Bruijn indices. Between definitions we count the binders crossed (lambda, Pi, fields).
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Scope {
    binding: Option<usize>,
    under: u32,
}

type Node = (TmId, Scope);

#[derive(Default)]
struct Bindings(Vec<(Scope, Node)>);

impl Bindings {
    fn bind(&mut self, parent: Scope, value: Node) -> Scope {
        let index = self.0.len();
        self.0.push((parent, value));
        Scope {
            binding: Some(index),
            under: 0,
        }
    }

    fn lookup(&self, mut scope: Scope, mut index: u32) -> Option<Node> {
        while let Some(id) = scope.binding {
            let (parent, value) = self.0[id];
            index = index.checked_sub(scope.under)?;
            if index == 0 {
                return Some(value);
            }
            index -= 1;
            scope = parent;
        }
        None
    }

    fn children(&mut self, g: &Globals, (t, scope): Node, todo: &mut Vec<Node>) {
        let ts = g.terms();
        if let Tm::Let(_, ty, value, body) = ts.get(t) {
            let bound = self.bind(scope, (value, scope));
            todo.extend([(ty, scope), (value, scope), (body, bound)]);
        } else if scope.binding.is_none() {
            ts.each_child(t, &mut |child| todo.push((child, scope)));
        } else {
            for (child, under) in ts.children_under(t) {
                todo.push((
                    child,
                    Scope {
                        under: scope.under + under,
                        ..scope
                    },
                ));
            }
        }
    }
}

struct Check<'a> {
    g: &'a Globals,
    clear: HashSet<TmId>,
}

impl Check<'_> {
    /// A definition whose declared type ends in `Type` is itself a type former. Its withheld
    /// body can determine whether the carrier is opaque, so the structural check must stop.
    /// Value and proof definitions have a different codomain, and their bodies cannot change
    /// the carrier represented by the declared type. Walking that type still checks any opaque
    /// parameters it exposes.
    fn is_type_form(&self, mut t: TmId) -> Option<bool> {
        let ts = self.g.terms();
        loop {
            match ts.get(t) {
                Tm::Pi(_, _, body) | Tm::The(_, body) => t = body,
                Tm::Let(_, _, _, body) => t = body,
                Tm::Type(_) => return Some(true),
                _ => return Some(false),
            }
        }
    }

    fn fields(&self, todo: &mut Vec<Node>, fields: Fields) {
        todo.extend(
            (0..fields.len()).map(|i| (self.g.terms().field(fields, i).1, Scope::default())),
        );
    }

    fn push_definition(todo: &mut Vec<Node>, d: &Def) -> Option<()> {
        todo.push((d.ty, Scope::default()));
        match d.body {
            DefBody::Checked(body) => todo.push((body, Scope::default())),
            // A sealed definition is in the boundary of its subtype.
            DefBody::Sealed => {}
            _ => return None,
        }
        Some(())
    }

    fn definition(&mut self, name: &str) -> Option<bool> {
        let mut todo = Vec::new();
        let g = self.g;
        if let Some(id) = g.lookup(name) {
            Self::push_definition(&mut todo, g.def(id)?)?;
        } else {
            match g.lookup_data(name)? {
                DataName::Record(id) => {
                    let record = g.record(id)?;
                    todo.push((record.formation_ty, Scope::default()));
                    self.fields(&mut todo, record.fields);
                }
                DataName::Sort(s) => {
                    let data = g.data(s.data)?;
                    let sort = data.sorts.get(s.sort as usize)?;
                    todo.push((sort.formation_ty, Scope::default()));
                    for &i in &sort.cons {
                        todo.push((data.cons.get(i as usize)?.ctor_ty, Scope::default()));
                    }
                }
            }
        }
        let mut bindings = Bindings::default();
        let ts = g.terms();
        let mut seen = HashSet::new();
        while let Some(node @ (t, scope)) = todo.pop() {
            if !seen.insert(node) {
                continue;
            }
            match ts.get(t) {
                // Both operators take the common carrier first, including when it was implicit.
                Tm::App(f, a)
                    if let Tm::Def(id, _) = ts.get(f)
                        && matches!(&*g.def(id)?.name, "std.Path.◌≡◌" | "std.Logic.◌≢◌")
                        && self.contains_opaque((a, scope), &mut bindings)? =>
                {
                    return Some(true);
                }
                // AnTT may lift a shared solution or a case into a helper of this definition.
                Tm::Def(id, _) => {
                    let d = g.def(id)?;
                    if d.name
                        .strip_prefix(name)
                        .is_some_and(|rest| rest.starts_with('.'))
                    {
                        Self::push_definition(&mut todo, d)?;
                    }
                }
                _ => {}
            }
            bindings.children(g, node, &mut todo);
        }
        Some(false)
    }

    /// Reduce applications and projections before inspecting their children. A leveled mutex
    /// reads its level even when it protects a cell, and `source.Value` need not mention every
    /// type in the implementation of `source.decode`. If the head is stuck, inspect all children.
    fn reduce(
        &self,
        (mut t, mut scope): Node,
        bindings: &mut Bindings,
        todo: &mut Vec<Node>,
    ) -> Option<()> {
        enum Step {
            Apply(Node),
            Project(Name),
        }
        let ts = self.g.terms();
        let mut steps = Vec::new();
        loop {
            match ts.get(t) {
                Tm::App(f, a) => {
                    steps.push(Step::Apply((a, scope)));
                    t = f;
                }
                Tm::Proj(record, field) => {
                    steps.push(Step::Project(field));
                    t = record;
                }
                Tm::Var(i) => (t, scope) = bindings.lookup(scope, i.0)?,
                Tm::Let(_, _, value, body) => {
                    scope = bindings.bind(scope, (value, scope));
                    t = body;
                }
                Tm::The(_, body) => t = body,
                Tm::Def(id, _) => {
                    t = self.g.def(id)?.body.held()?;
                    scope = Scope::default();
                }
                Tm::Lam(_, body) => {
                    let Step::Apply(arg) = steps.pop()? else {
                        return None;
                    };
                    scope = bindings.bind(scope, arg);
                    t = body;
                }
                // A nominal record can be indexed by a whole implementation, including its
                // proofs. Only what the fields use of that index belongs to the carrier.
                // Records are non-recursive and field i binds the preceding i fields.
                Tm::RecordTy(id, _) => {
                    let record = self.g.record(id)?;
                    if steps.len() != record.nparams() {
                        return None;
                    }
                    let mut parameters = Scope::default();
                    for step in steps.into_iter().rev() {
                        let Step::Apply(arg) = step else { return None };
                        parameters = bindings.bind(parameters, arg);
                    }
                    for i in 0..record.fields.len() {
                        let field = ts.field(record.fields, i).1;
                        todo.push((
                            field,
                            Scope {
                                under: i as u32,
                                ..parameters
                            },
                        ));
                    }
                    return Some(());
                }
                Tm::Rec(fields) => {
                    let Step::Project(name) = steps.pop()? else {
                        return None;
                    };
                    t = (0..fields.len())
                        .map(|i| ts.field(fields, i))
                        .find(|(field, _)| *field == name)?
                        .1;
                }
                _ => return None,
            }
            if steps.is_empty() {
                todo.push((t, scope));
                return Some(());
            }
        }
    }

    /// First search the shared term graph, including every argument and local definition.
    /// Without a possible occurrence there is no need to instantiate anything. Reducing every
    /// application eagerly can expand a small graph of mathematical definitions exponentially.
    fn contains_opaque(&mut self, ty: Node, bindings: &mut Bindings) -> Option<bool> {
        let mut roots = vec![(ty.0, Scope::default())];
        let mut scope = ty.1;
        while let Some(id) = scope.binding {
            let (parent, value) = bindings.0[id];
            roots.push((value.0, Scope::default()));
            scope = parent;
        }
        if self.walk(roots, None) == Some(false) {
            return Some(false);
        }
        // An unused argument or an unrelated projection may have been the only occurrence.
        self.walk(vec![ty], Some(bindings))
    }

    /// Follow aliases and nominal fields. Cache only closed walks, and only on success.
    fn walk(&mut self, mut todo: Vec<Node>, mut bindings: Option<&mut Bindings>) -> Option<bool> {
        let mut seen = HashSet::new();
        let ts = self.g.terms();
        while let Some(node @ (t, scope)) = todo.pop() {
            if scope.binding.is_none() && self.clear.contains(&t) || !seen.insert(node) {
                continue;
            }
            match ts.get(t) {
                Tm::DataTy(s, _) => {
                    let data = self.g.data(s.data)?;
                    let sort = data.sorts.get(s.sort as usize)?;
                    if &*sort.name == OPAQUE {
                        return Some(true);
                    }
                    for &i in &sort.cons {
                        self.fields(&mut todo, data.cons.get(i as usize)?.fields);
                    }
                }
                Tm::RecordTy(r, _) => self.fields(&mut todo, self.g.record(r)?.fields),
                Tm::Def(id, _) => {
                    let d = self.g.def(id)?;
                    match d.body {
                        DefBody::Checked(body) => todo.push((body, Scope::default())),
                        DefBody::Sealed => todo.push((d.ty, Scope::default())),
                        // A withheld type former is genuinely unknown. For a value or proof,
                        // its declared type is enough to establish the carrier and avoids
                        // treating an unavailable proof body as part of the value.
                        DefBody::Withheld if self.is_type_form(d.ty)? => return None,
                        DefBody::Withheld => todo.push((d.ty, Scope::default())),
                        DefBody::Assumed | DefBody::Symbol(_) => {}
                    }
                }
                _ => match bindings.as_deref_mut() {
                    None => ts.each_child(t, &mut |child| todo.push((child, scope))),
                    Some(env) => match ts.get(t) {
                        Tm::Var(i) => todo.extend(env.lookup(scope, i.0)),
                        Tm::Let(_, _, value, body) => {
                            todo.push((body, env.bind(scope, (value, scope))))
                        }
                        Tm::App(..) | Tm::Proj(..)
                            if self.reduce(node, env, &mut todo).is_some() => {}
                        _ => env.children(self.g, node, &mut todo),
                    },
                },
            }
        }
        self.clear.extend(
            seen.into_iter()
                .filter_map(|(t, s)| s.binding.is_none().then_some(t)),
        );
        Some(false)
    }
}
