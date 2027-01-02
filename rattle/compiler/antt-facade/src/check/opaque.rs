// SPDX-License-Identifier: Apache-2.0

//! An equality in a contract compares mathematical values. A value containing Opaque drops
//! information which a reader could reasonably take the equality to guarantee.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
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

/// Whether it's in a module that the compiler generates from a crate. Its claims compare what bytes read as
/// with a cell's value, which misleads no one. No author writes a helper there, and what a clause says is
/// checked where it's stated.
fn is_generated(name: &str) -> bool {
    let library = name.split('.').next().unwrap_or(name);
    library.starts_with("Rattle-") && !states_contracts(library)
}

/// Whether it's in a logic library, and not in a crate's or in the prelude of what the compiler generates.
/// The compiler's claims and proofs by hand use the program logic, but an author's statement can too.
fn is_logic(name: &str) -> bool {
    !name.starts_with("Rattle-") && !name.starts_with("RattleGenerated.Prelude.")
}

/// Whether an author states contracts in it: `specs/`, `specs/Impls.antt`, or the `ForTests` of either,
/// each of which the prover makes a library of its own.
fn states_contracts(library: &str) -> bool {
    let mut path = Vec::from_iter(library.split(JOINER));
    if path.last() == Some(&"ForTests") {
        path.pop();
    }
    matches!(path[..], [.., "specs"] | [.., "crate", "impls"])
}

fn specs(library: &Library) -> bool {
    matches!(library.source, Source::Files(_)) && states_contracts(&library.name)
}

fn is_equality(name: &str) -> bool {
    matches!(name, "std.Path.◌≡◌" | "std.Logic.◌≢◌")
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
        comparing: HashMap::new(),
        is_restating: false,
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
        // `Rattle.<crate>.descriptions.checks` restates what `contracts` and `crate.contracts` state, with each
        // bound spelled out. So `where Cell<u8>: Clone` has the trait's own clauses at that type there, which
        // no author wrote of it. Helpers are followed only from the others.
        let library = module.split('.').next().unwrap_or(module);
        check.is_restating = matches!(
            library.split(JOINER).collect::<Vec<_>>()[..],
            [_, _, "descriptions", "checks"]
        );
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

/// Equal bindings are one, so a shared term is walked once in each scope rather than once for each use.
#[derive(Default)]
struct Bindings(Vec<(Scope, Node)>, HashMap<(Scope, Node), usize>);

impl Bindings {
    fn bind(&mut self, g: &Globals, parent: Scope, mut value: Node) -> Scope {
        while let Tm::Var(i) = g.terms().get(value.0)
            && let Some(known) = self.lookup(value.1, i.0)
        {
            value = known;
        }
        let index = *self.1.entry((parent, value)).or_insert_with(|| {
            self.0.push((parent, value));
            self.0.len() - 1
        });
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
            let bound = self.bind(g, scope, (value, scope));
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

/// What an application or a projection comes to.
enum Reduced {
    /// Its head's body, or the fields of a record type.
    To(Vec<Node>),
    /// It ends at this head, which still has these arguments and projections, the last one first.
    Stuck(Node, Vec<Step>),
}

enum Step {
    Apply(Node),
    Project(Name),
}

struct Check<'a> {
    g: &'a Globals,
    clear: HashSet<TmId>,
    holding: HashMap<DefId, bool>,
    /// For each statement, the places of the parameters whose types it may compare values of.
    comparing: HashMap<TmId, BTreeSet<usize>>,
    /// Whether it's the compiler's restatement of clauses that are also checked where an author's are stated.
    is_restating: bool,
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

    /// Whether it's a nominal type or a named one in `Type 0`, whatever its arguments are. The universes are
    /// predicative, so the kernel lets none of its values hold a type. An interface may withhold what a name
    /// stands for, and its type still settles this.
    fn is_in_lowest_universe(&self, mut ty: TmId) -> Option<bool> {
        let ts = self.g.terms();
        while let Tm::App(f, _) = ts.get(ty) {
            ty = f;
        }
        let mut formation = match ts.get(ty) {
            Tm::RecordTy(id, _) => self.g.record(id)?.formation_ty,
            Tm::DataTy(s, _) => {
                let data = self.g.data(s.data)?;
                data.sorts.get(s.sort as usize)?.formation_ty
            }
            Tm::Def(id, _) => self.g.def(id)?.ty,
            _ => return Some(false),
        };
        while let Tm::Pi(_, _, body) = ts.get(formation) {
            formation = body;
        }
        Some(self.is_lowest_universe(formation))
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
                _ if self.is_in_lowest_universe(t)? => {}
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
        let (mut bindings, mut opaque) = (Bindings::default(), HashMap::new());
        let ts = g.terms();
        let mut seen = HashSet::new();
        while let Some(node @ (t, _)) = todo.pop() {
            if !seen.insert(node) {
                continue;
            }
            match ts.get(t) {
                Tm::App(..) | Tm::Proj(..) => {
                    if self.compares_opaque(node, &mut bindings, &mut opaque, &mut todo)? {
                        return Some(true);
                    }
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

    /// Whether an application is an equality on a type that contains `Opaque`. If it instead gives such a
    /// type to another definition, as in `Equal {Cell} a b`, adds what that states of it to `todo`. That
    /// definition's own check saw only a type variable there.
    fn compares_opaque(
        &mut self,
        node: Node,
        bindings: &mut Bindings,
        opaque: &mut HashMap<Node, bool>,
        todo: &mut Vec<Node>,
    ) -> Option<bool> {
        let ts = self.g.terms();
        let ((mut head, mut scope), mut arguments, mut is_projected) = (node, Vec::new(), false);
        loop {
            match ts.get(head) {
                Tm::App(f, a) => {
                    arguments.push((a, scope));
                    head = f;
                }
                // It may be a field of a record of relations.
                Tm::Proj(record, _) => (head, is_projected) = (record, true),
                Tm::The(_, body) => head = body,
                // A `let` names it. Whose it is decides whether to follow it.
                Tm::Var(i) if let Some(known) = bindings.lookup(scope, i.0) => {
                    (head, scope) = known;
                }
                _ => break,
            }
        }
        match ts.get(head) {
            // Both operators take the common carrier first, including when it was implicit.
            Tm::Def(id, _) if is_equality(&self.g.def(id)?.name) => {
                // The arguments are still the last one first.
                let Some(&carrier) = arguments.last() else {
                    return Some(false);
                };
                return self.holds_opaque(carrier, bindings, opaque);
            }
            _ => {}
        }
        if self.is_restating {
            return Some(false);
        }
        arguments.reverse();
        for place in self.compared_by(head, arguments.len(), is_projected)? {
            // What is missing is an argument where this is used.
            if let Some(&argument) = arguments.get(place)
                // If a body isn't at hand, what the definition compares decides.
                && self.may_hold_opaque(argument, bindings) != Some(false)
            {
                return self.follow(node, head, bindings, opaque, todo);
            }
        }
        Some(false)
    }

    /// Adds what an application states once its head has its arguments.
    fn follow(
        &mut self,
        node: Node,
        head: TmId,
        bindings: &mut Bindings,
        opaque: &mut HashMap<Node, bool>,
        todo: &mut Vec<Node>,
    ) -> Option<bool> {
        let ts = self.g.terms();
        match self.reduce(node, bindings) {
            Reduced::To(nodes) => todo.extend(nodes),
            Reduced::Stuck((t, _), steps) if let Tm::DataTy(s, _) = ts.get(t) => {
                let data = self.g.data(s.data)?;
                let Some(scope) = self.parameters(&steps, data.nparams(), bindings) else {
                    return Some(false);
                };
                for &i in &data.sorts.get(s.sort as usize)?.cons {
                    todo.extend(self.telescope(data.cons.get(i as usize)?.fields, scope));
                }
            }
            Reduced::Stuck((t, scope), steps) => {
                if let Tm::Def(id, _) = ts.get(t) {
                    let d = self.g.def(id)?;
                    // As in `let eq = ◌≡◌ in eq {A = A} a b`.
                    if is_equality(&d.name)
                        && let Some(Step::Apply(carrier)) = steps.last()
                    {
                        return self.holds_opaque(*carrier, bindings, opaque);
                    }
                    // Its body isn't at hand, so it may compare them. But a proof gives no statement, even
                    // if it's a record that the proofs here project from.
                    if let DefBody::Withheld = d.body
                        && self.holds_type(id)?
                    {
                        return None;
                    }
                }
                if t != head {
                    todo.push((t, scope));
                }
            }
        }
        Some(false)
    }

    /// Whether what it returns is a proposition or a type. A formula of the separation logic isn't: a
    /// proof by hand can say that a cell's bytes read as its value, which misleads no one.
    fn is_statement(&self, mut ty: TmId) -> Option<bool> {
        let ts = self.g.terms();
        loop {
            match ts.get(ty) {
                Tm::Pi(_, _, body)
                | Tm::Lam(_, body)
                | Tm::The(_, body)
                | Tm::Let(_, _, _, body) => ty = body,
                Tm::SubTy(family, _, _) => ty = family,
                Tm::App(f, _) => ty = f,
                Tm::Def(id, _) => match self.meaning(self.g.def(id)?) {
                    Some(body) => ty = body,
                    None => return Some(false),
                },
                Tm::Type(_) => return Some(true),
                _ => return Some(false),
            }
        }
    }

    /// The places of the arguments that this head may compare values of, if they are types. It errs towards
    /// more, and only saves following the rest, whose bodies can lead to most of the logic.
    fn compared_by(
        &mut self,
        head: TmId,
        given: usize,
        is_projected: bool,
    ) -> Option<BTreeSet<usize>> {
        let ts = self.g.terms();
        // Each body, with how many parameters and fields are around it, and where its parameters end.
        let (count, bodies, name, ty) = match ts.get(head) {
            Tm::Def(id, _) => {
                let d = self.g.def(id)?;
                if is_generated(&d.name) || !(is_projected || self.is_statement(d.ty)?) {
                    return Some(BTreeSet::new());
                }
                let Some(mut body) = self.meaning(d) else {
                    // Nothing says what a withheld one compares.
                    let all = if let DefBody::Withheld = d.body {
                        self.arity(d.ty)
                    } else {
                        0
                    };
                    return Some((0..all).collect());
                };
                let mut count = 0;
                loop {
                    match ts.get(body) {
                        Tm::Lam(_, inner) => (body, count) = (inner, count + 1),
                        Tm::The(_, inner) => body = inner,
                        _ => break,
                    }
                }
                (count, vec![(body, count as u32)], &d.name, d.ty)
            }
            Tm::RecordTy(id, _) => {
                let record = self.g.record(id)?;
                if is_generated(&record.name) {
                    return Some(BTreeSet::new());
                }
                let count = record.nparams();
                let field = |i| (ts.field(record.fields, i).1, (count + i) as u32);
                let bodies = (0..record.fields.len()).map(field).collect();
                (count, bodies, &record.name, record.formation_ty)
            }
            Tm::DataTy(s, _) => {
                let data = self.g.data(s.data)?;
                let sort = data.sorts.get(s.sort as usize)?;
                if is_generated(&sort.name) {
                    return Some(BTreeSet::new());
                }
                let (count, mut bodies) = (data.nparams(), Vec::new());
                for &i in &sort.cons {
                    let fields = data.cons.get(i as usize)?.fields;
                    let field = |i| (ts.field(fields, i).1, (count + i) as u32);
                    bodies.extend((0..fields.len()).map(field));
                }
                (count, bodies, &sort.name, sort.formation_ty)
            }
            // A function that is an argument here, or a field of one.
            Tm::Var(_) | Tm::Lam(..) | Tm::Let(..) | Tm::The(..) | Tm::Rec(_) => {
                return Some((0..given).collect());
            }
            _ => return Some(BTreeSet::new()),
        };
        if let Some(known) = self.comparing.get(&head) {
            return Some(known.clone());
        }
        // A data type can name itself, always with the same parameters.
        self.comparing.insert(head, BTreeSet::new());

        let (mut places, mut todo, mut seen) = (BTreeSet::new(), bodies.clone(), HashSet::new());
        while let Some((t, under)) = todo.pop() {
            if !seen.insert((t, under)) {
                continue;
            }
            ts.push_children_under(t, under, &mut todo);
            let (mut inner, mut arguments, mut is_projected) = (t, Vec::new(), false);
            loop {
                match ts.get(inner) {
                    Tm::App(f, a) => {
                        arguments.push(a);
                        inner = f;
                    }
                    Tm::Proj(record, _) => (inner, is_projected) = (record, true),
                    _ => break,
                }
            }
            arguments.reverse();
            let compared = if let Tm::Def(id, _) = ts.get(inner)
                && is_equality(&self.g.def(id)?.name)
            {
                BTreeSet::from([0])
            } else {
                self.compared_by(inner, arguments.len(), is_projected)?
            };
            for place in compared {
                if let Some(&argument) = arguments.get(place) {
                    self.parameters_in(argument, under, count, &mut places);
                } else if bodies.contains(&(t, under)) {
                    // As in `Same = Equal`, the body's missing arguments are the next of its own.
                    places.insert(count + place - arguments.len());
                }
            }
        }
        // Only what carries a type can choose the one to compare at. That bounds what is followed, however much
        // a statement says of other data.
        let (domains, plain) = self.domains(ty);
        let is_logic = is_logic(name);
        for place in Vec::from_iter(places.iter().copied()) {
            let carries = match domains.get(place) {
                // The logic's statements about a contract, such as what its callers may do, also take the types
                // in it, and compare what their bytes read as. Only a helper is given the type itself.
                Some(&domain) if is_logic => matches!(ts.get(domain), Tm::Type(_)),
                Some(&domain) => {
                    self.mentions_universe(domain)?
                        || self.ends_in_variable(domain)
                            && !(place < plain && self.is_of_small_parameter(&domains[..=place]))
                }
                None => !is_logic,
            };
            if !carries {
                places.remove(&place);
            }
        }
        self.comparing.insert(head, places.clone());
        Some(places)
    }

    /// The types of its parameters, and how many of those come before any alias, whose binders aren't
    /// parameters.
    fn domains(&self, mut ty: TmId) -> (Vec<TmId>, usize) {
        let ts = self.g.terms();
        let (mut domains, mut plain) = (Vec::new(), None);
        loop {
            match ts.get(ty) {
                Tm::Pi(_, domain, body) => {
                    domains.push(domain);
                    ty = body;
                    continue;
                }
                Tm::The(_, body) => {
                    ty = body;
                    continue;
                }
                _ => {}
            }
            plain.get_or_insert(domains.len());
            match ts.get(ty) {
                Tm::Let(_, _, _, body) | Tm::Lam(_, body) => ty = body,
                // An alias, such as `Relation A`.
                Tm::App(f, _) => ty = f,
                Tm::Def(id, _) if let Some(body) = self.g.def(id).and_then(|d| self.meaning(d)) => {
                    ty = body;
                }
                _ => return (domains, plain.unwrap_or_default()),
            }
        }
    }

    /// Whether the last of these returns a value of an earlier parameter that is a type in `Type 0`, or that
    /// makes one. Such a value holds no type, while that of `{R : Type 1} → R` may.
    fn is_of_small_parameter(&self, domains: &[TmId]) -> bool {
        let ts = self.g.terms();
        let Some((&last, earlier)) = domains.split_last() else {
            return false;
        };
        let (mut ty, mut under) = (last, 0);
        let index = loop {
            match ts.get(ty) {
                Tm::Pi(_, _, body) => (ty, under) = (body, under + 1),
                Tm::App(f, _) => ty = f,
                Tm::The(_, body) => ty = body,
                Tm::Var(i) => break i.0,
                _ => return false,
            }
        };
        let Some(&(mut of)) = (index.checked_sub(under))
            .and_then(|out| earlier.len().checked_sub(out as usize + 1))
            .and_then(|place| earlier.get(place))
        else {
            return false;
        };
        while let Tm::Pi(_, _, body) = ts.get(of) {
            of = body;
        }
        self.is_lowest_universe(of)
    }

    fn is_lowest_universe(&self, ty: TmId) -> bool {
        let ts = self.g.terms();
        matches!(ts.get(ty), Tm::Type(level) if ts.get_level(level).summands() == (0, &[]))
    }

    fn arity(&self, mut ty: TmId) -> usize {
        let mut count = 0;
        loop {
            match self.g.terms().get(ty) {
                Tm::Pi(_, _, body) => (ty, count) = (body, count + 1),
                Tm::The(_, body) | Tm::Let(_, _, _, body) => ty = body,
                _ => return count,
            }
        }
    }

    /// Adds the places of the `count` outermost of the `under` binders that it names. One that names
    /// another binder, such as a `let`, may have any of them from there.
    fn parameters_in(&self, t: TmId, under: u32, count: usize, places: &mut BTreeSet<usize>) {
        let ts = self.g.terms();
        let (mut todo, mut seen) = (vec![(t, 0)], HashSet::new());
        while let Some((t, inner)) = todo.pop() {
            if !seen.insert((t, inner)) {
                continue;
            }
            if let Tm::Var(i) = ts.get(t)
                && let Some(out) = i.0.checked_sub(inner)
                && let Some(level) = under.checked_sub(out + 1)
            {
                match (level as usize) < count {
                    true => _ = places.insert(level as usize),
                    false => places.extend(0..count),
                }
            }
            ts.push_children_under(t, inner, &mut todo);
        }
    }

    fn holds_opaque(
        &mut self,
        node: Node,
        bindings: &mut Bindings,
        known: &mut HashMap<Node, bool>,
    ) -> Option<bool> {
        if let Some(&it) = known.get(&node) {
            return Some(it);
        }
        let it = self.contains_opaque(node, bindings)?;
        known.insert(node, it);
        Some(it)
    }

    /// The scope of a nominal type's `count` parameters. `None` if it has too few arguments.
    fn parameters(&self, steps: &[Step], count: usize, bindings: &mut Bindings) -> Option<Scope> {
        if steps.len() < count {
            return None;
        }
        let mut scope = Scope::default();
        for step in steps.iter().rev().take(count) {
            let Step::Apply(argument) = step else {
                return None;
            };
            scope = bindings.bind(self.g, scope, *argument);
        }
        Some(scope)
    }

    /// Field i binds the preceding i fields.
    fn telescope(&self, fields: Fields, parameters: Scope) -> Vec<Node> {
        let field = |i| {
            let scope = Scope {
                under: i as u32,
                ..parameters
            };
            (self.g.terms().field(fields, i).1, scope)
        };
        (0..fields.len()).map(field).collect()
    }

    /// Reduce applications and projections before inspecting their children. A leveled mutex
    /// reads its level even when it protects a cell, and `source.Value` need not mention every
    /// type in the implementation of `source.decode`.
    fn reduce(&mut self, (mut t, mut scope): Node, bindings: &mut Bindings) -> Reduced {
        let g = self.g;
        let ts = g.terms();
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
                Tm::Var(i) if let Some(known) = bindings.lookup(scope, i.0) => (t, scope) = known,
                Tm::Let(_, _, value, body) => {
                    scope = bindings.bind(g, scope, (value, scope));
                    t = body;
                }
                Tm::The(_, body) => t = body,
                Tm::Def(id, _)
                    if g.def(id).is_some_and(|d| !is_equality(&d.name))
                        && self.holds_type(id) == Some(true)
                        && let Some(body) = g.def(id).and_then(|d| self.meaning(d)) =>
                {
                    t = body;
                    scope = Scope::default();
                }
                Tm::Lam(_, body) if let Some(Step::Apply(argument)) = steps.last() => {
                    scope = bindings.bind(g, scope, *argument);
                    steps.pop();
                    t = body;
                }
                // A nominal record can be indexed by a whole implementation, including its
                // proofs. Only what the fields use of that index belongs to the carrier.
                // Records are non-recursive.
                Tm::RecordTy(id, _)
                    if let Some(record) = g.record(id)
                        && steps.len() == record.nparams()
                        && let Some(scope) = self.parameters(&steps, steps.len(), bindings) =>
                {
                    return Reduced::To(self.telescope(record.fields, scope));
                }
                Tm::Rec(fields)
                    if let Some(Step::Project(name)) = steps.last()
                        && let Some((_, value)) = (0..fields.len())
                            .map(|i| ts.field(fields, i))
                            .find(|(field, _)| field == name) =>
                {
                    steps.pop();
                    t = value;
                }
                _ => return Reduced::Stuck((t, scope), steps),
            }
            if steps.is_empty() {
                return Reduced::To(vec![(t, scope)]);
            }
        }
    }

    /// Its body. That of a sealed definition is in the boundary of its type.
    fn meaning(&self, d: &Def) -> Option<TmId> {
        let ts = self.g.terms();
        match d.body {
            DefBody::Checked(body) => Some(body),
            DefBody::Sealed => match ts.get(d.ty) {
                Tm::SubTy(_, _, body) => match ts.get(body) {
                    Tm::Sys(parts) if parts.len() == 2 => Some(ts.arg(parts, 1)),
                    Tm::Sys(_) => None,
                    _ => Some(body),
                },
                _ => None,
            },
            DefBody::Assumed | DefBody::Symbol(_) | DefBody::Withheld => None,
        }
    }

    /// Search the shared term graph, including every argument and local definition. Without a possible
    /// occurrence there is no need to instantiate anything.
    fn may_hold_opaque(&mut self, ty: Node, bindings: &Bindings) -> Option<bool> {
        let mut roots = vec![(ty.0, Scope::default())];
        // A bound value can name what its own scope binds.
        let (mut scopes, mut reached) = (vec![ty.1], HashSet::new());
        while let Some(scope) = scopes.pop() {
            if let Some(id) = scope.binding
                && reached.insert(id)
            {
                let (parent, value) = bindings.0[id];
                roots.push((value.0, Scope::default()));
                scopes.extend([parent, value.1]);
            }
        }
        self.walk(roots, None)
    }

    /// Reducing every application eagerly can expand a small graph of mathematical definitions
    /// exponentially, so this first looks for a possible occurrence.
    fn contains_opaque(&mut self, ty: Node, bindings: &mut Bindings) -> Option<bool> {
        if self.may_hold_opaque(ty, bindings) == Some(false) {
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
                            todo.push((body, env.bind(self.g, scope, (value, scope))))
                        }
                        // If the head is stuck, inspect all children.
                        Tm::App(..) | Tm::Proj(..)
                            if let Reduced::To(nodes) = self.reduce(node, env) =>
                        {
                            todo.extend(nodes)
                        }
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

abbrev Ignores : Type 1 → Type 0
Ignores _ = Bool

record Small (S : Source) : Type 0 where
  held : S.Value
  value : Ignores Source

record Proof (A : Type 0) : Type 0 where
  value : A
  is : Id _ value value

record Steps (A : Type 0) : Type 1 where
  step : (B : Type 0) → B → A → A

record Relations (A : Type 0) : Type 1 where
  same : A → A → Type 0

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
abbrev small : Type 0
small = Small (record { Value = Bool })

abbrev steps : Type 1
steps = (A : Type 0) → Steps A
abbrev relations : Type 1
relations = (A : Type 0) → Relations A
";

    fn globals() -> Globals {
        let checked = check_file_with(TYPES, CheckOptions::on(StackBudget::UNLIMITED));
        assert!(checked.accepted(), "PREMISE");
        checked.globals
    }

    /// Admits `held-NAME`, whose type is `NAME` and whose body isn't here.
    fn withhold(g: &mut Globals, name: &str) -> TmId {
        let ty = g
            .lookup(&format!("{TEXT_MODULE}.{name}"))
            .expect("admitted");
        let ty = g.def(ty).and_then(|d| d.body.held()).expect("held");
        let held = g.prepare_withheld_definition(&format!("held-{name}"), &[], ty, &[]);
        let (id, held) = (held.id(), PreparedItem::Def(held));
        let checking = g.begin_checking(&[&held]);
        (checking.worker(StackBudget::UNLIMITED))
            .admit_trusted(TrustedAdmission::granted_by_the_user(), held)
            .expect("on trust");
        g.finish_checking(checking);
        g.terms().add(Tm::Def(id, g.terms().level_args(&[])))
    }

    fn checking(g: &Globals) -> Check<'_> {
        Check {
            g,
            clear: HashSet::new(),
            holding: HashMap::new(),
            comparing: HashMap::new(),
            is_restating: false,
        }
    }

    #[test]
    fn a_withheld_proof_that_gives_no_relation_compares_nothing() {
        let mut g = globals();
        // It could be a cell's type, since its body isn't here.
        let ty = withhold(&mut g, "former");
        for (name, record, expected) in [
            ("steps", "Steps", Some(false)),
            ("relations", "Relations", None),
        ] {
            let held = withhold(&mut g, name);
            let Some(DataName::Record(id)) = g.lookup_data(&format!("{TEXT_MODULE}.{record}"))
            else {
                panic!("{record} is a record");
            };
            let ts = g.terms();
            let (field, _) = ts.field(g.record(id).expect("admitted").fields, 0);
            let term = ts.add(Tm::Proj(ts.add(Tm::App(held, ty)), field));
            let found = checking(&g).compares_opaque(
                (term, Scope::default()),
                &mut Bindings::default(),
                &mut HashMap::new(),
                &mut Vec::new(),
            );
            assert_eq!(found, expected, "{name}");
        }
    }

    #[test]
    fn a_withheld_type_holds_no_type_only_in_the_lowest_universe() {
        let mut g = globals();
        // `held-family : Bool → Type 0` and `held-Kind : Type 1`, which could be `Type 0`.
        for (name, expected) in [("family", Some(false)), ("Kind", Some(true))] {
            let held = withhold(&mut g, name);
            let ty = g.terms().add(Tm::App(held, held));
            assert_eq!(checking(&g).mentions_universe(ty), expected, "{name}");
        }
    }

    #[test]
    fn a_withheld_body_is_trusted_only_where_it_can_hold_no_type() {
        let mut g = globals();
        let hiding = [
            "former", "family", "alias", "source", "sources", "payload", "cast",
        ];
        let plain = [
            "boolean",
            "equation",
            "polymorphic",
            "predicate",
            "proof",
            "small",
        ];
        for (name, expected) in
            (hiding.iter().map(|it| (it, None))).chain(plain.iter().map(|it| (it, Some(false))))
        {
            let term = withhold(&mut g, name);
            let found =
                checking(&g).contains_opaque((term, Scope::default()), &mut Bindings::default());
            assert_eq!(found, expected, "{name}");
        }
    }
}
