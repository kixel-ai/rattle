// SPDX-License-Identifier: Apache-2.0

//! An equality in a contract compares mathematical values. A value containing Opaque drops
//! information which a reader could reasonably take the equality to guarantee.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use antt_terms::Globals;
use antt_terms::globals::DataName;
use antt_terms::globals::Def;
use antt_terms::globals::DefBody;
use antt_terms::syntax::DefId;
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
        holding: HashMap::new(),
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
    holding: HashMap<DefId, bool>,
}

impl Check<'_> {
    /// Whether a definition could hold a type that its arguments don't name. Nothing else that a
    /// definition holds is part of a carrier, so its body needn't be searched. That also keeps
    /// proofs out, which can lead to most of a crate.
    fn holds_type(&mut self, id: DefId) -> Option<bool> {
        if let Some(&known) = self.holding.get(&id) {
            return Some(known);
        }
        let holds = self.mentions_universe(self.g.def(id)?.ty)?;
        self.holding.insert(id, holds);
        Some(holds)
    }

    /// Whether it is the type of a type parameter, or of a family of types.
    fn ends_in_universe(&self, mut ty: TmId) -> bool {
        loop {
            match self.g.terms().get(ty) {
                Tm::Pi(_, _, body) | Tm::The(_, body) | Tm::Let(_, _, _, body) => ty = body,
                Tm::Type(_) => return true,
                _ => return false,
            }
        }
    }

    /// Whether what it returns has the type of a variable, or of one that is applied.
    fn ends_in_variable(&self, mut ty: TmId) -> bool {
        loop {
            match self.g.terms().get(ty) {
                Tm::Pi(_, _, body) | Tm::The(_, body) | Tm::Let(_, _, _, body) => ty = body,
                Tm::App(f, _) => ty = f,
                Tm::Var(_) => return true,
                _ => return false,
            }
        }
    }

    /// Whether a value of this type could have a type in it. It errs towards yes. What a function
    /// takes is no part of its value, since its caller's arguments are searched too.
    fn mentions_universe(&self, ty: TmId) -> Option<bool> {
        let ts = self.g.terms();
        let (mut todo, mut seen) = (vec![ty], HashSet::new());
        while let Some(t) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            match ts.get(t) {
                Tm::Type(_) => return Some(true),
                Tm::Pi(_, domain, body) => {
                    todo.push(body);
                    // `A → A` returns only what it is given. But with a proof of `A ≡ Type 0`, or
                    // anything else that speaks of a universe, it could return a type of its own.
                    if self.ends_in_variable(body) && !self.ends_in_universe(domain) {
                        todo.push(domain);
                    }
                }
                Tm::The(_, body) => todo.push(body),
                Tm::Let(_, _, value, body) => todo.extend([value, body]),
                Tm::RecordTy(id, _) => {
                    let fields = self.g.record(id)?.fields;
                    todo.extend((0..fields.len()).map(|i| ts.field(fields, i).1));
                }
                Tm::DataTy(s, _) => {
                    let data = self.g.data(s.data)?;
                    for &i in &data.sorts.get(s.sort as usize)?.cons {
                        let fields = data.cons.get(i as usize)?.fields;
                        todo.extend((0..fields.len()).map(|i| ts.field(fields, i).1));
                    }
                }
                Tm::Def(id, _) => {
                    let d = self.g.def(id)?;
                    todo.push(d.body.held().unwrap_or(d.ty));
                }
                Tm::App(..) => {
                    let (mut head, mut arguments) = (t, Vec::new());
                    while let Tm::App(f, a) = ts.get(head) {
                        arguments.push(a);
                        head = f;
                    }
                    arguments.reverse();
                    // Each motive of an eliminator ends in a universe if it makes a type. The
                    // types that it can make are in its methods.
                    if let Tm::Elim(s, _) = ts.get(head) {
                        let data = self.g.data(s.data)?;
                        let motives = data.nparams()..data.nparams() + data.nsorts();
                        let kept = arguments.iter().enumerate();
                        todo.extend(kept.filter(|(i, _)| !motives.contains(i)).map(|(_, a)| *a));
                    } else {
                        todo.push(head);
                        todo.extend(arguments);
                    }
                }
                // The rest are faces, which are values of the same type.
                Tm::ExtBody(family, _) | Tm::SubTy(family, _, _) => todo.push(family),
                // The line of a coercion is the type of what it moves.
                Tm::Coe(_, _, _, value) => todo.push(value),
                _ => ts.each_child(t, &mut |child| todo.push(child)),
            }
        }
        Some(false)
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
        &mut self,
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
                    if !self.holds_type(id)? {
                        return None;
                    }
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
                Tm::Def(id, _) if !self.holds_type(id)? => {}
                Tm::Def(id, _) => {
                    let d = self.g.def(id)?;
                    match d.body {
                        DefBody::Checked(body) => todo.push((body, Scope::default())),
                        DefBody::Sealed => todo.push((d.ty, Scope::default())),
                        DefBody::Withheld => return None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use antt_elab::session::{CheckOptions, TEXT_MODULE, check_file_with};
    use antt_terms::StackBudget;
    use antt_terms::globals::PreparedItem;
    use antt_terms::trust::TrustedAdmission;

    /// The type of `NAME-type`, for a definition whose body isn't here.
    const TYPES: &str = "\
data Bool : Type 0 where
  false : Bool
  true : Bool

record Source : Type 1 where
  Value : Type 0

record Holder : Type 1 where
  source : Source

data Some (A : Type 1) : Type 1 where
  some : A → Some A

abbrev Kind : Type 2
Kind = Type 1

abbrev Holds : Bool → Type 0
Holds false = Bool
Holds true = Bool → Bool

record Proof (A : Type 0) : Type 0 where
  value : A
  is : Id _ value value

abbrev former : Type 1
former = Type 0
abbrev family : Type 1
family = Bool → Type 0
abbrev alias : Type 2
alias = Kind
abbrev source : Type 1
source = Source
abbrev sources : Type 1
sources = Bool → Holder
abbrev payload : Type 1
payload = Some Source
abbrev cast : Type 2
cast = (A : Type 1) → Id (Type 1) A (Type 0) → A

abbrev boolean : Type 0
boolean = Bool
abbrev equation : Type 0
equation = (b : Bool) → Id Bool b b
abbrev polymorphic : Type 1
polymorphic = (A : Type 0) → A → A
abbrev predicate : Type 0
predicate = (b : Bool) → Holds b
abbrev proof : Type 0
proof = Proof Bool
";

    #[test]
    fn a_withheld_body_is_trusted_only_where_it_can_hold_no_type() {
        let stack = StackBudget::UNLIMITED;
        let checked = check_file_with(TYPES, CheckOptions::on(stack));
        assert!(checked.accepted(), "PREMISE");
        let mut g = checked.globals;
        let hiding = [
            "former", "family", "alias", "source", "sources", "payload", "cast",
        ];
        let plain = ["boolean", "equation", "polymorphic", "predicate", "proof"];
        for (name, expected) in
            (hiding.iter().map(|it| (it, None))).chain(plain.iter().map(|it| (it, Some(false))))
        {
            let ty = g
                .lookup(&format!("{TEXT_MODULE}.{name}"))
                .expect("admitted");
            let ty = g.def(ty).and_then(|d| d.body.held()).expect("held");
            let held = g.prepare_withheld_definition(&format!("held-{name}"), &[], ty, &[]);
            let (id, held) = (held.id(), PreparedItem::Def(held));
            let checking = g.begin_checking(&[&held]);
            (checking.worker(stack))
                .admit_trusted(TrustedAdmission::granted_by_the_user(), held)
                .expect("on trust");
            g.finish_checking(checking);

            let term = g.terms().add(Tm::Def(id, g.terms().level_args(&[])));
            let mut check = Check {
                g: &g,
                clear: HashSet::new(),
                holding: HashMap::new(),
            };
            let found = check.contains_opaque((term, Scope::default()), &mut Bindings::default());
            assert_eq!(found, expected, "{name}");
        }
    }
}
