// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What a definition shows to other modules, and what it may not show them.
//!
//! The rule: a private definition cannot show up in a public unfoldable definition (or abbrev) unless it is unfolded there (or is
//! an abbrev), in which case it will be unfolded by the printer in any context where it is not visible. Its goal is that whatever antt prints in a
//! module can be written there: a body that other modules can come to see names nothing that they cannot name, unless a print can unfold it for them.
//!
//! This file holds the refusal. A definition is SHOWN if it is `pub` and other modules can unfold it: it is an `abbrev`, or it is marked
//! `unfoldable`. In the body of a shown definition, its `where` blocks included, a private definition, of the file or of a module above it, is allowed only if it
//! unfolds there: it is an `abbrev`; or it is named on the shown definition's `unfolding` line, on the line of a definition that is named there, and so on. To
//! name one function of a `mutual` block is to open it and the members it reaches. Within a shown block, private members may be called and their bodies
//! are held to the rule too. Of a definition of another file only its own name counts: what its line or its block unfolds with it is not known here.
//!
//! Four rules widen it:
//! - what unfolds in a shown body is shown with it, so its own body is held to the rule too ([`Scoper::goes_through`]). So is a `pub` definition that the line of an
//!   `unfoldable pub` one opens for other modules.
//! - the signature of every `pub` declaration is held to it, with nothing unfolded ([`Scoper::signature_shows_nothing_private`]).
//! - a private data type, record, constructor or axiom of the file has no body, so it is never allowed.
//! - an `abbrev` with an `unfolding` line of its own unfolds only where what that line names does, and an `unfold g in e` needs `g` on the line, unless it is a field whose type has one element at most.
//!
//! The rule reads through [`Rule`], so what a host builds ([`Built`]) is held to the last of these by the code that holds a text to it. The core looks for the private names in what a host builds.

use super::*;
use crate::hash::Map;
use crate::matter::NamedItem;
use crate::matter::scope::{Finding, MOST_FURTHER, MarksThatShow, ShownDefinition, ShownItem};

/// What the rule needs to know of a definition that the file has declared ([`Scoper::definitions`]).
#[derive(Clone, Debug)]
pub(super) struct Declared {
    /// it is an `abbrev`
    abbreviation: bool,
    /// it is an `axiom`: it has no body, so nothing unfolds it, whatever line names it, and it takes no `abbrev`
    axiom: bool,
    /// the definitions on its `unfolding` line, its own or its block's
    line: Vec<GlobalId>,
    /// it stands in a `mutual` block, which carries its marks and its line
    in_a_block: bool,
    /// the members it calls directly: a call of one is no global's name in `names`
    siblings: Vec<GlobalId>,
    /// it is held to the rule by itself: it is `pub`, and an `abbrev` or `unfoldable`
    shown: bool,
    /// what its body names, each with what the `unfold … in`s around the name open ([`named_in_the_body`])
    names: Vec<(GlobalId, Vec<GlobalId>)>,
    /// what the `unfold … in`s in its body open
    unfolds: Vec<GlobalId>,
}

/// The definitions that are unfolded at a place.
type Open = Arc<Set<GlobalId>>;

/// Names in a body, before the block's members have global ids ([`Scoper::note_definitions`]).
pub(crate) struct Body {
    name: TokIx,
    private: bool,
    names: Vec<(GlobalId, Vec<GlobalId>)>,
    unfolds: Vec<GlobalId>,
    calls: Set<TokIx>,
}

/// Every place in the bodies of `clauses`, and in the types and bodies of the functions in their `where` blocks, that names a global ([`Ast::definitions_named`]).
fn named_in_the_body(ast: &Ast, clauses: &[Clause]) -> Vec<(Span, GlobalId, Vec<GlobalId>)> {
    let mut out = Vec::new();
    // (the blocks are gone through by a loop: they nest as deep as a text likes)
    // (a `where`-bound function's type is part of the body that it stands in; the definition's own type is not)
    let mut todo: Vec<(&Ast, &[Clause], Option<TmRef>)> = vec![(ast, clauses, None)];
    while let Some((ast, clauses, ty)) = todo.pop() {
        let roots: Vec<TmRef> = clauses.iter().map(|c| c.body).chain(ty).collect();
        out.append(&mut ast.definitions_named(&roots));
        // (an `open` line of the block is no part of the body: each use is a projection there)
        for w in clauses.iter().flat_map(|c| &c.where_) {
            if let ScopedKind::Function { clauses, ty, .. } = &w.kind {
                todo.push((&w.ast, clauses, Some(*ty)));
            }
        }
    }
    out
}

/// Every name that an `unfold … in` opens in the body that `clauses` are, `where` blocks included, with its place ([`Ast::unfolded_below`]).
fn unfolded_in_the_body(ast: &Ast, clauses: &[Clause]) -> Vec<(Span, GlobalId)> {
    let mut out = Vec::new();
    let mut todo: Vec<(&Ast, &[Clause], Option<TmRef>)> = vec![(ast, clauses, None)];
    while let Some((ast, clauses, ty)) = todo.pop() {
        let roots: Vec<TmRef> = clauses.iter().map(|c| c.body).chain(ty).collect();
        out.append(&mut ast.unfolded_below(&roots));
        for w in clauses.iter().flat_map(|c| &c.where_) {
            if let ScopedKind::Function { clauses, ty, .. } = &w.kind {
                todo.push((&w.ast, clauses, Some(*ty)));
            }
        }
    }
    out
}

/// Every pending sibling mentioned in a body or in any nested `where` body or type.
fn sibling_mentions_in_the_body(ast: &Ast, clauses: &[Clause], siblings: &[TokIx]) -> Set<TokIx> {
    let mut out = Set::new();
    let mut todo: Vec<(&Ast, &[Clause], Option<TmRef>)> = vec![(ast, clauses, None)];
    while let Some((ast, clauses, ty)) = todo.pop() {
        let roots: Vec<TmRef> = clauses.iter().map(|c| c.body).chain(ty).collect();
        out.extend(ast.mentions(&roots, siblings).into_iter().map(|(_, t)| t));
        for w in clauses.iter().flat_map(|c| &c.where_) {
            if let ScopedKind::Function { clauses, ty, .. } = &w.kind {
                todo.push((&w.ast, clauses, Some(*ty)));
            }
        }
    }
    out
}

/// The bodies of the group `g`; `private`: a function that is no member of a block is not marked `pub`.
pub(super) fn bodies_of(g: &Scoped, private: bool) -> Vec<Body> {
    let mut siblings = Vec::new();
    let mut sketch = false;
    if let ScopedKind::Mutual(ms) = &g.kind
        && ms
            .iter()
            .any(|m| matches!(m.kind, ScopedKind::Function { .. }))
    {
        // A hole can call back into any component. The refiner keeps such a block together.
        siblings = g.declared_names();
        let mut todo = Vec::from_iter(ms);
        while let Some(m) = todo.pop() {
            if m.ast.has_a_hole() {
                sketch = true;
                break;
            }
            todo.extend(m.below());
        }
    }
    let of = |m: &Scoped, private: bool| match &m.kind {
        ScopedKind::Function { name, clauses, .. } => {
            let names = named_in_the_body(&m.ast, clauses);
            let unfolds = unfolded_in_the_body(&m.ast, clauses);
            // The enclosing block's functions are hidden inside a `where`.
            let calls = if sketch {
                siblings.iter().copied().collect()
            } else if siblings.is_empty() {
                Set::new()
            } else {
                sibling_mentions_in_the_body(&m.ast, clauses, &siblings)
            };
            Some(Body {
                name: *name,
                private,
                names: names.into_iter().map(|(_, n, u)| (n, u)).collect(),
                unfolds: unfolds.into_iter().map(|(_, g)| g).collect(),
                calls,
            })
        }
        ScopedKind::Open {
            openee,
            defines: Some(name),
            ..
        } => {
            let names = m.ast.definitions_named(&[*openee]).into_iter();
            let unfolds = m.ast.unfolded_below(&[*openee]).into_iter();
            let names = names.map(|(_, n, u)| (n, u)).collect();
            Some(Body {
                name: *name,
                private,
                names,
                unfolds: unfolds.map(|(_, g)| g).collect(),
                calls: Set::new(),
            })
        }
        _ => None,
    };
    match &g.kind {
        ScopedKind::Mutual(members) => members.iter().filter_map(|m| of(m, m.private)).collect(),
        _ => of(g, private).into_iter().collect(),
    }
}

/// The name of a declaration, and the terms that other modules see of it if it is `pub`.
fn signature_of(m: &Scoped) -> Option<(TokIx, Vec<TmRef>)> {
    let of = |binders: &[Binder]| binders.iter().map(|b| b.ty).collect::<Vec<TmRef>>();
    let (name, mut roots) = match &m.kind {
        ScopedKind::Function { name, ty, .. } => (*name, vec![*ty]),
        ScopedKind::Data(d) => {
            let mut roots = of(&d.params);
            roots.push(d.ty);
            roots.extend(d.cons.iter().map(|c| c.ty));
            (d.name, roots)
        }
        ScopedKind::Record(r) => {
            let mut roots = of(&r.params);
            roots.push(r.ty);
            let public = (r.fields.iter().zip(&r.field_public)).filter(|(_, public)| **public);
            roots.extend(public.map(|((_, ty), _)| *ty));
            (r.name, roots)
        }
        _ => return None,
    };
    roots.extend(m.modules.iter().flat_map(|(_, binders, _)| of(binders)));
    Some((name, roots))
}

/// What the signatures of the group's private declarations name, each by the token of its name.
pub(super) fn signatures_of(g: &Scoped, private: bool) -> Vec<(TokIx, Vec<GlobalId>)> {
    let members = match &g.kind {
        ScopedKind::Mutual(members) => &members[..],
        _ => std::slice::from_ref(g),
    };
    let named = |m: &Scoped| {
        let (name, roots) = signature_of(m)?;
        let names = m.ast.definitions_named(&roots).into_iter();
        Some((name, names.map(|it| it.1).collect()))
    };
    let members = members.iter().filter(|m| private || m.private);
    members.filter_map(named).collect()
}

/// A private definition that a shown body may not name.
#[derive(Clone, Copy)]
struct Found {
    /// the name in the shown body: the definition's own, or that of the definition through which it is shown
    at: Span,
    item: GlobalId,
    /// the shown definition
    user: TokIx,
    /// the definition in whose body the private one stands, if that is not the shown body itself: a print unfolds it
    through: Option<GlobalId>,
    /// `item` is no private name: an `unfold … in` opens it, and the shown definition's line does not
    by_an_unfold: bool,
}

/// How other modules can come to see a definition's body: the marks on it, or on its `mutual` block.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Abbreviation,
    Unfoldable,
    /// `unfoldable abbrev`, which has an `unfolding` line
    Both,
    Bundle,
}

/// Records in `definitions` what `sealing` says of each of `declared`: one function, or (`block`) the functions of a `mutual` block. Each comes with the token of its name, by which
/// `bodies` has what its body names.
fn note(
    definitions: &mut Map<GlobalId, Declared>,
    declared: &[(TokIx, GlobalId)],
    sealing: &Sealing,
    block: bool,
    mut bodies: Vec<Body>,
) {
    for (tok, g) in declared {
        let body = bodies
            .iter()
            .position(|b| b.name == *tok)
            .map(|i| bodies.swap_remove(i));
        let siblings = match &body {
            Some(b) if !b.calls.is_empty() => declared
                .iter()
                .filter(|(t, _)| t != tok && b.calls.contains(t))
                .map(|(_, o)| *o)
                .collect(),
            _ => Vec::new(),
        };
        let (private, names, unfolds) = body.map_or((true, Vec::new(), Vec::new()), |b| {
            (b.private, b.names, b.unfolds)
        });
        let noted = Declared {
            abbreviation: !sealing.opaque,
            axiom: sealing.axiom,
            line: sealing.unfolding.iter().map(|(_, on)| *on).collect(),
            in_a_block: block,
            siblings,
            shown: !private && (!sealing.opaque || sealing.unfoldable),
            names,
            unfolds,
        };
        definitions.insert(*g, noted);
    }
}

/// What [`Rule::what_is_shown`] finds.
struct WhatIsShown {
    how: Shown,
    /// it is a `mutual` block
    block: bool,
    /// what the line opens
    open: Open,
    found: Vec<Found>,
}

/// Where a refusal stands, the shown definition that it is of, and what it lists, each with [`Found::through`].
type Listed = (Span, TokIx, Vec<(GlobalId, Option<GlobalId>)>);

impl WhatIsShown {
    /// What the refusal says of what was found: of one kind ([`Found::by_an_unfold`]), and for one definition.
    fn first_of_the_kind(&self, by_an_unfold: bool) -> Option<Listed> {
        let of_the_kind = |f: &&Found| f.by_an_unfold == by_an_unfold && f.through != Some(f.item);
        let mut found = Vec::from_iter(self.found.iter().filter(of_the_kind));
        found.sort_by_key(|f| (f.at.start, f.at.end));
        let &Found { at, user, .. } = *found.first()?;
        let mut items: Vec<(GlobalId, Option<GlobalId>)> = Vec::new();
        for f in &found {
            if f.user == user && !items.iter().any(|(item, _)| *item == f.item) {
                items.push((f.item, f.through));
            }
        }
        Some((at, user, items))
    }
}

/// A shown body has an `unfold … in` that opens more than the line of its definition does.
pub(crate) struct BeyondTheLine {
    pub why: ScopeError,
    /// what they open so
    opened: Vec<GlobalId>,
    /// One stands in the body of another definition, or opens what is private to a module above. Then the group is refused as it is. If not, that turns on the types of the forms, which the
    /// refiner knows.
    pub through_another: bool,
}

impl BeyondTheLine {
    /// Leaves the refusal with the group, for the refiner ([`Ast::refused_for_a_form`]).
    pub(crate) fn leave_with(self, g: &mut Scoped) {
        let first = match &mut g.kind {
            ScopedKind::Mutual(members) => &mut members[0].ast,
            _ => &mut g.ast,
        };
        first.refuse_for_a_form(self.why, self.opened);
    }
}

/// What the rule asks of the check that it stands in, and the rule itself: of a file's text ([`Scoper`]), or of what a host builds ([`Built`]).
trait Rule {
    fn kind_of(&self, g: GlobalId) -> GlobalKind;
    /// The item's own name.
    fn name_of(&self, g: GlobalId) -> &str;
    fn is_of_this_file(&self, g: GlobalId) -> bool;
    /// What was noted of `g`, if it is a definition that the file has declared ([`note`]).
    fn definition(&self, g: GlobalId) -> Option<&Declared>;
    /// Whether the file has declared `g`, and not as `pub`.
    fn is_private(&self, g: GlobalId) -> bool;
    /// [`Scoper::is_private_above_and_shut`]
    fn is_shut_above(&self, g: GlobalId) -> bool;
    /// The item `g` as a finding holds it, by its own name.
    fn item_named(&self, g: GlobalId) -> NamedItem;
    /// [`Scoper::named_at`]
    fn spelled_at(&self, tok: TokIx) -> NamedItem;

    /// What the group `g`, a function or a `mutual` block, shows to other modules that it may not. `None`: they do not see its body. `private`: as for [`Scoper::shows_no_private_definition`].
    fn what_is_shown(&self, g: &Scoped, private: bool) -> Option<WhatIsShown> {
        let how = match (g.sealing.opaque, g.sealing.unfoldable) {
            (false, false) => Shown::Abbreviation,
            (false, true) => Shown::Both,
            (true, true) if g.sealing.bundle => Shown::Bundle,
            (true, true) => Shown::Unfoldable,
            (true, false) => return None,
        };
        let open = self.open_where_these_are(g.sealing.unfolding.iter().map(|(_, on)| *on));
        let open = Arc::new(open);
        let mut found: Vec<Found> = Vec::new();
        let (block, first) = match &g.kind {
            _ if private => return None,
            ScopedKind::Function { name, clauses, .. } => {
                self.private_definitions_in(&g.ast, clauses, &open, *name, &mut found);
                (false, *name)
            }
            ScopedKind::Mutual(members) => {
                // (Private bodies can be used in a public one. Check all of them here, before the split.)
                let name_of = |m: &Scoped| match &m.kind {
                    ScopedKind::Function { name, .. } => Some(*name),
                    _ => None,
                };
                let first = members.iter().filter(|m| !m.private).find_map(name_of)?;
                for m in members {
                    if let ScopedKind::Function { name, clauses, .. } = &m.kind {
                        let user = if m.private { first } else { *name };
                        self.private_definitions_in(&m.ast, clauses, &open, user, &mut found);
                    }
                }
                (true, first)
            }
            _ => return None,
        };
        // (Whoever unfolds it unfolds what its line names, and can write the `pub` ones among those, whether the body names them or not.)
        let (mut names, mut met) = (Vec::new(), Set::new());
        for &(at, on) in (g.sealing.unfolding.iter()).filter(|_| g.sealing.unfoldable) {
            let mut todo = vec![on];
            while let Some(item) = todo.pop() {
                let Some(d) = self.definition(item).filter(|_| met.insert(item)) else {
                    continue;
                };
                todo.extend(d.line.iter().chain(&d.siblings));
                if !self.is_private(item) {
                    names.push((at, item, open.clone()));
                }
            }
        }
        self.goes_through(names.into_iter(), &open, first, &mut found);
        Some(WhatIsShown {
            how,
            block,
            open,
            found,
        })
    }

    /// The refusal for the `unfold … in`s in `shown` that open more than the line does.
    fn opens_beyond_the_line(&self, shown: &WhatIsShown) -> Option<BeyondTheLine> {
        let (at, user, items) = shown.first_of_the_kind(true)?;
        let finding = Finding::UnfoldInAShownBodyOpensMoreThanTheLine {
            opened: self.shown_items(&items),
            shown: self.shown_definition(user, shown.how, shown.block),
        };
        let all = || shown.found.iter().filter(|it| it.by_an_unfold);
        Some(BeyondTheLine {
            why: ScopeError::of(at, finding),
            opened: all().map(|it| it.item).collect(),
            through_another: all().any(|it| it.through.is_some()),
        })
    }

    /// `items`, each with the definition in whose body it stands, as a finding holds them.
    fn shown_items(&self, items: &[(GlobalId, Option<GlobalId>)]) -> Vec<ShownItem> {
        (items.iter())
            .map(|(item, through)| ShownItem {
                item: self.item_named(*item),
                through: (through.filter(|by| !self.name_of(*by).contains('@')))
                    .map(|by| self.item_named(by)),
            })
            .collect()
    }

    /// The definition that is declared at `user`, as a finding holds it. `block`: it stands in a `mutual` block.
    fn shown_definition(&self, user: TokIx, how: Shown, block: bool) -> Box<ShownDefinition> {
        Box::new(ShownDefinition {
            name: self.spelled_at(user),
            marks: match how {
                Shown::Abbreviation => MarksThatShow::Abbrev,
                Shown::Unfoldable => MarksThatShow::Unfoldable,
                Shown::Both => MarksThatShow::Both,
                Shown::Bundle => MarksThatShow::Bundle,
            },
            in_a_block: block,
        })
    }

    /// The definitions that are unfolded wherever all of `named` are: those, what unfolds with each of them, and so on.
    fn open_where_these_are(&self, named: impl Iterator<Item = GlobalId>) -> Set<GlobalId> {
        let mut open = Set::new();
        self.opens(&mut open, named);
        open
    }

    /// Puts [`Self::open_where_these_are`] of `named` into `open`.
    fn opens(&self, open: &mut Set<GlobalId>, named: impl Iterator<Item = GlobalId>) {
        let mut todo: Vec<GlobalId> = named.collect();
        while let Some(g) = todo.pop() {
            if open.insert(g)
                && let Some(d) = self.definition(g)
            {
                todo.extend(d.line.iter().chain(&d.siblings).copied());
            }
        }
    }

    /// Puts on `found` each place in the body that `clauses` are ([`named_in_the_body`]) that names a private definition which is not allowed there, with that definition
    /// and `user`. `open`: what is unfolded in that body.
    ///
    /// What a print unfolds for an outsider is shown with the body: an `abbrev` of the file that the body names, and a definition that is unfolded there (if it is `pub`, by the line). So the bodies
    /// of those are gone through likewise, and those of what they name. What is found there stands at the name in `clauses` that led to it.
    fn private_definitions_in(
        &self,
        ast: &Ast,
        clauses: &[Clause],
        open: &Open,
        user: TokIx,
        found: &mut Vec<Found>,
    ) {
        for (at, item) in unfolded_in_the_body(ast, clauses) {
            if !self.unfolds_where(item, open) {
                found.push(Found {
                    at,
                    item,
                    user,
                    through: None,
                    by_an_unfold: true,
                });
            }
        }
        let names = named_in_the_body(ast, clauses).into_iter();
        let names = names.map(|(at, item, unfolded)| (at, item, self.with(open, &unfolded)));
        self.goes_through(names, open, user, found);
    }

    /// `open`, and what is unfolded wherever all of `more` are.
    fn with(&self, open: &Open, more: &[GlobalId]) -> Open {
        if more.iter().all(|g| open.contains(g)) {
            return open.clone();
        }
        let mut all = (**open).clone();
        self.opens(&mut all, more.iter().copied());
        Arc::new(all)
    }

    /// [`Self::private_definitions_in`] for `names`, each with its place and what is unfolded there. `for_all`: what the shown definition's line opens.
    ///
    /// A definition is gone through with what is unfolded at all the places that lead to it, so the order of the names does not count. The last declared goes first: all
    /// that names it has then been gone through, but for the other functions of its block.
    fn goes_through(
        &self,
        names: impl Iterator<Item = (Span, GlobalId, Open)>,
        for_all: &Set<GlobalId>,
        user: TokIx,
        found: &mut Vec<Found>,
    ) {
        let mut met = Vec::from_iter(names.map(|(at, item, open)| (at, item, open, None)));
        let mut waiting = std::collections::BTreeMap::<_, (Span, Open, _)>::new();
        let mut gone_through: Map<GlobalId, Open> = Map::default();
        loop {
            for (at, item, open, through) in met.drain(..) {
                // (A private constructor of the file is told as its type, which carries the mark. Another file's is left as it is: to look at its type's row, which the text
                // does not name, would be one more read in the checked file.)
                let item = match self.kind_of(item) {
                    GlobalKind::Con { sort } if self.is_private(item) => sort,
                    _ => item,
                };
                let refused = Found {
                    at,
                    item,
                    user,
                    through,
                    by_an_unfold: false,
                };
                let Some(d) = self.definition(item) else {
                    if self.is_private_and_has_no_body(item)
                        || (!open.contains(&item) && self.is_shut_above(item))
                    {
                        found.push(refused);
                    } else if !for_all.contains(&item)
                        && open.contains(&item)
                        && self.is_shut_above(item)
                    {
                        // (only a form lets it pass, and the core does not look at it)
                        let (through, by_an_unfold) = (Some(item), true);
                        found.push(Found {
                            through,
                            by_an_unfold,
                            ..refused
                        });
                    }
                    continue;
                };
                // (an `abbrev` with a line of its own unfolds only where all that the line names does)
                let unfolds = |open| !d.axiom && self.unfolds_where(item, open);
                let private = self.is_private(item);
                if private && !unfolds(&open) {
                    found.push(refused);
                }
                // (What is shown by itself has been held to the rule. A `pub` one that only an `unfold … in` on the way opens stays shut for other modules.)
                if d.shown || !unfolds(if private { &open } else { for_all }) {
                    continue;
                }
                let then = (waiting.get(&item).map(|it| &it.1)).or(gone_through.get(&item));
                let open = match then {
                    None => open,
                    Some(then) if !Arc::ptr_eq(then, &open) && then.any(|g| !open.contains(g)) => {
                        Arc::new(then.filtered(|g| open.contains(g)))
                    }
                    Some(_) => {
                        let first = |it: &&mut (Span, Open, _)| {
                            at.start < it.0.start && open.len() == it.1.len()
                        };
                        if let Some(it) = waiting.get_mut(&item).filter(first) {
                            (it.0, it.2) = (at, through);
                        }
                        continue;
                    }
                };
                waiting.insert(item, (at, open, through));
            }
            let Some((item, (at, open, through))) = waiting.pop_last() else {
                return;
            };
            let Some(d) = self.definition(item) else {
                continue;
            };
            met.extend(d.siblings.iter().map(|s| (at, *s, open.clone(), through)));
            let through = Some(item);
            for opened in d.unfolds.iter().filter(|g| !self.unfolds_where(**g, &open)) {
                found.push(Found {
                    at,
                    item: *opened,
                    user,
                    through,
                    by_an_unfold: true,
                });
            }
            let names = d.names.iter();
            met.extend(names.map(|(n, unfolded)| (at, *n, self.with(&open, unfolded), through)));
            gone_through.insert(item, open);
        }
    }

    /// Whether `g` unfolds where `open` is unfolded: it is among those, or it is an `abbrev` of the file and all that its line names does. (A definition of another
    /// file counts only if it is among them.) An axiom of the file holds nothing shut: to name it on a line, or in an `unfold … in`, seals nothing.
    fn unfolds_where(&self, g: GlobalId, open: &Set<GlobalId>) -> bool {
        let (mut todo, mut seen) = (vec![g], Set::new());
        while let Some(g) = todo.pop() {
            if open.contains(&g) || !seen.insert(g) {
                continue;
            }
            match self.definition(g) {
                Some(d) if d.abbreviation || d.axiom => todo.extend(d.line.iter().copied()),
                _ => return false,
            }
        }
        true
    }

    /// Whether `g` is a private data type, record or constructor of the file, or the projection function of a private field. It has no body, so no print can
    /// unfold it.
    fn is_private_and_has_no_body(&self, g: GlobalId) -> bool {
        match self.kind_of(g) {
            GlobalKind::Sort | GlobalKind::Record | GlobalKind::Con { .. } => self.is_private(g),
            GlobalKind::Field { public, .. } => !public && self.is_of_this_file(g),
            _ => false,
        }
    }
}

impl Rule for Scoper<'_, '_> {
    fn kind_of(&self, g: GlobalId) -> GlobalKind {
        self.globals.get(g).kind
    }

    fn name_of(&self, g: GlobalId) -> &str {
        self.globals.looks().get(g).name
    }

    fn is_of_this_file(&self, g: GlobalId) -> bool {
        self.globals.file_of(g) == self.file
    }

    fn definition(&self, g: GlobalId) -> Option<&Declared> {
        self.definitions.get(&g)
    }

    fn is_private(&self, g: GlobalId) -> bool {
        self.private_globals.contains(&g)
    }

    fn is_shut_above(&self, g: GlobalId) -> bool {
        self.is_private_above_and_shut(g)
    }

    fn item_named(&self, g: GlobalId) -> NamedItem {
        self.item_by_its_own_name(g)
    }

    fn spelled_at(&self, tok: TokIx) -> NamedItem {
        self.named_at(tok)
    }
}

impl Scoper<'_, '_> {
    /// [`note`], of what this file declares.
    pub(super) fn note_definitions(
        &mut self,
        declared: &[(TokIx, GlobalId)],
        sealing: &Sealing,
        block: bool,
        bodies: Vec<Body>,
    ) {
        note(&mut self.definitions, declared, sealing, block, bodies);
    }

    /// Refuses the group `g`, a function or a `mutual` block, if it is shown and its body, or what its line opens for other modules, names a private definition that is not allowed there.
    /// `private`: the function is not marked `pub`; of a block each member says so for itself. The refusal stands at the first such name and lists them all, of one kind (private names, or `unfold … in`s); of a
    /// block, those that count for the same `pub` member.
    /// The refusal for `unfold … in`s of its own text is left with the group, since it turns on their types.
    pub(super) fn shows_no_private_definition(
        &mut self,
        g: &mut Scoped,
        private: bool,
    ) -> SResult<()> {
        let Some(shown) = self.what_is_shown(g, private) else {
            return Ok(());
        };
        if let Some(refusal) = self.names_what_is_private(&shown, !g.sealing.unfolding.is_empty()) {
            return Err(refusal);
        }
        match self.opens_beyond_the_line(&shown) {
            Some(it) if it.through_another => Err(it.why),
            Some(it) => {
                it.leave_with(g);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// The refusal for the private names that are met in `shown`. `has_a_line`: the shown definition has an `unfolding` line.
    fn names_what_is_private(
        &mut self,
        shown: &WhatIsShown,
        has_a_line: bool,
    ) -> Option<ScopeError> {
        let (at, user, items) = shown.first_of_the_kind(false)?;
        let how = shown.how;
        // (a line seals an `abbrev` that has none, and it helps only a definition that has a body)
        let definitions = (items.iter()).all(|(g, _)| {
            self.globals.get(*g).kind == GlobalKind::Def
                && !self.definitions.get(g).is_some_and(|d| d.axiom)
        });
        // (An `abbrev` with a line of its own does not unfold everywhere, and a function of a block or an axiom cannot be an `abbrev`: there the advice would lead nowhere.)
        let plain = |g: &GlobalId| {
            (self.definitions.get(g))
                .is_some_and(|d| d.line.is_empty() && !d.in_a_block && !d.axiom)
        };
        let may_be_abbreviations = items.iter().all(|(g, _)| plain(g));
        let [behind, in_signatures] =
            [Some(&shown.open), None].map(|it| self.further(&items, user, it));
        let finding = Finding::PrivateInAShownBody {
            private: self.shown_items(&items),
            shown: self.shown_definition(user, how, shown.block),
            may_be_abbreviations,
            may_go_on_the_line: definitions && (how != Shown::Abbreviation || has_a_line),
            behind,
            in_signatures,
        };
        Some(ScopeError::of(at, finding))
    }

    /// What of this file would be refused next, and so on, if `items` were unfolded beside `open`, or with no `open` were marked `pub`. It stops past [`MOST_FURTHER`].
    fn further(
        &mut self,
        items: &[(GlobalId, Option<GlobalId>)],
        user: TokIx,
        open: Option<&Open>,
    ) -> Vec<ShownItem> {
        self.leaving_no_mark(|s| {
            let mut all = Vec::from_iter(items.iter().map(|it| it.0));
            let (nothing, at, mut from) = (Arc::new(Set::new()), Span::default(), 0);
            while from < all.len() && all.len() - items.len() <= MOST_FURTHER {
                let (new, mut found) = (all[from..].to_vec(), Vec::new());
                from = all.len();
                let (open, names) = match open {
                    Some(open) => (s.with(open, &all), new),
                    None => {
                        let stated = new.iter().filter_map(|g| s.stated.get(g));
                        (Arc::clone(&nothing), stated.flatten().copied().collect())
                    }
                };
                let names = names.into_iter().map(|g| (at, g, open.clone()));
                s.goes_through(names, &open, user, &mut found);
                found.retain(|it| !it.by_an_unfold && s.private_globals.contains(&it.item));
                let mut met = all.iter().copied().collect::<Set<_>>();
                all.extend(found.iter().map(|it| it.item).filter(|it| met.insert(*it)));
            }
            let more = all[items.len()..].iter().take(MOST_FURTHER + 1);
            s.shown_items(&Vec::from_iter(more.map(|&g| (g, None))))
        })
    }

    /// Refuses the group `g` if it is `pub` and its signature names something private that no print can unfold there. A signature is read with nothing unfolded,
    /// and other modules see that of every `pub` declaration. So only an `abbrev` with no `unfolding` line is allowed, whose body is then shown with it.
    /// The signature: a definition's type; a data type's parameters, its type and its constructors' types; a record's parameters, its type and the types of its `pub`
    /// fields; and the parameters of the `module _` blocks around the group. `private`: the group is not marked `pub`; of a block each member says so for itself.
    pub(super) fn signature_shows_nothing_private(
        &mut self,
        g: &Scoped,
        private: bool,
    ) -> SResult<()> {
        let members: Vec<(&Scoped, bool)> = match &g.kind {
            ScopedKind::Mutual(members) => members.iter().map(|m| (m, m.private)).collect(),
            _ => vec![(g, private)],
        };
        // (In a block a member names another by a pending name, which is no global yet. The private types of the block and their constructors, each with its type's
        // name, which carries the mark:)
        let mut pending: Vec<(TokIx, TokIx)> = Vec::new();
        for (m, _) in members.iter().filter(|(_, private)| *private) {
            match &m.kind {
                ScopedKind::Data(d) => {
                    pending.push((d.name, d.name));
                    pending.extend(
                        d.cons
                            .iter()
                            .flat_map(|c| c.names.iter().map(|n| (*n, d.name))),
                    );
                }
                ScopedKind::Record(r) => pending.push((r.name, r.name)),
                _ => {}
            }
        }
        let pending_names: Vec<TokIx> = pending.iter().map(|(n, _)| *n).collect();
        for (m, private) in members {
            if private {
                continue;
            }
            let Some((name, roots)) = signature_of(m) else {
                continue;
            };
            let mut siblings = m.ast.mentions(&roots, &pending_names);
            siblings.sort_by_key(|(at, _)| (at.start, at.end));
            if let Some(&(at, first)) = siblings.first() {
                let of = pending
                    .iter()
                    .find(|(n, _)| *n == first)
                    .map_or(first, |(_, ty)| *ty);
                // (a type of the same block, which is no item yet: it is held by its spelling)
                let finding = Finding::PrivateInAPublicSignature {
                    private: vec![ShownItem {
                        item: self.named_at(of),
                        through: None,
                    }],
                    declared: self.named_at(name),
                    may_be_abbreviations: false,
                    in_signatures: Vec::new(),
                    in_a_private_block: self.in_a_private_block(),
                };
                return self.finds(at, finding);
            }
            let mut found: Vec<Found> = Vec::new();
            let nothing = Arc::new(Set::new());
            let mut names = Vec::new();
            for (at, item, _) in m.ast.definitions_named(&roots) {
                // (an `abbrev` with a line of its own is sealed under that line, and nothing is unfolded in a signature)
                let sealed = (self.definitions.get(&item))
                    .is_some_and(|d| d.abbreviation && !d.line.is_empty());
                if sealed && self.private_globals.contains(&item) {
                    found.push(Found {
                        at,
                        item,
                        user: name,
                        through: None,
                        by_an_unfold: false,
                    });
                } else {
                    names.push((at, item, nothing.clone()));
                }
            }
            self.goes_through(names.into_iter(), &nothing, name, &mut found);
            // (an `unfold … in` in the body of an `abbrev` that a signature names is not refused here)
            found.retain(|f| !f.by_an_unfold);
            found.sort_by_key(|f| (f.at.start, f.at.end));
            let Some(&Found { at, .. }) = found.first() else {
                continue;
            };
            let mut items: Vec<(GlobalId, Option<GlobalId>)> = Vec::new();
            for f in &found {
                if !items.iter().any(|(item, _)| *item == f.item) {
                    items.push((f.item, f.through));
                }
            }
            let plain = |g: &GlobalId| {
                (self.definitions.get(g)).is_some_and(|d| {
                    d.line.is_empty() && !d.in_a_block && !d.abbreviation && !d.axiom
                })
            };
            let finding = Finding::PrivateInAPublicSignature {
                private: self.shown_items(&items),
                declared: self.named_at(name),
                may_be_abbreviations: items.iter().all(|(g, _)| plain(g)),
                in_signatures: self.further(&items, name, None),
                in_a_private_block: self.in_a_private_block(),
            };
            return self.finds(at, finding);
        }
        Ok(())
    }

    /// Refuses the arguments that `line` lists, which the `pub` name `name` passes on at `at`, if they name something private that no print can unfold.
    pub(super) fn arguments_show_nothing_private(
        &self,
        (at, line): (Span, GlobalId),
        name: TokIx,
    ) -> SResult<()> {
        let mut found = Vec::new();
        let nothing = Arc::new(Set::new());
        self.goes_through(
            [(at, line, nothing.clone())].into_iter(),
            &nothing,
            name,
            &mut found,
        );
        found.retain(|f| !f.by_an_unfold);
        if found.is_empty() {
            return Ok(());
        }
        let items = Vec::from_iter(found.iter().map(|f| (f.item, None)));
        let finding = Finding::PrivateInAPublicSignature {
            private: self.shown_items(&items),
            declared: self.named_at(name),
            may_be_abbreviations: false,
            in_signatures: Vec::new(),
            in_a_private_block: self.in_a_private_block(),
        };
        self.finds(at, finding)
    }

    /// Whether `g` is a private definition of a module above this one, whose private names this file sees, and stays shut for other modules. That module's table says
    /// so of the row: it is not `pub`, and whoever is outside may not unfold it.
    ///
    /// It sees less than the file's own side does. The table is at hand only if a line or a path of this file names that
    /// module. It does not tell an `abbrev` with no line from a definition that is marked `unfoldable`: a private one of the latter kind is allowed here. An `abbrev` with
    /// a line counts as shut.
    ///
    /// What is asked of the table is written down by the row's spelling, which the text's own name for `g` has usually asked for already. A name that came by another
    /// table adds one read.
    fn is_private_above_and_shut(&self, g: GlobalId) -> bool {
        let file = self.globals.file_of(g);
        if file == self.file || !self.globals.get(g).kind.may_be_unfolded() {
            return false;
        }
        let (Some(home), Some(here)) = (self.homes.get(&file), self.module_name.as_deref()) else {
            return false;
        };
        // (only a module at or below it sees a module's private rows)
        if !ModuleExports::seen_whole_from(home, here) {
            return false;
        }
        let name = self.globals.get(g).name;
        (self.available.sorted())
            .filter_map(|(_, table)| table.as_ref().ok())
            .filter(|table| table.whole && table.module == *home)
            .any(|table| {
                (self.asked.named(table, name).into_iter()).any(|row| {
                    row.global == g && !row.public && !self.asked.unfolds_outside(table, row)
                })
            })
    }
}

/// What the groups of one host's entry have declared, as the rule needs to know it.
#[derive(Default)]
pub(crate) struct Built {
    definitions: Map<GlobalId, Declared>,
    private: Set<GlobalId>,
    /// some body so far has an `unfold … in`
    has_forms: bool,
}

/// The check that a built group stands in.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub toks: Toks<'a>,
    pub globals: &'a GlobalTable,
    /// the file that the groups are of
    pub file: FileId,
    /// the module that declares an item, if the entry knows it
    pub home_of: &'a dyn Fn(GlobalId) -> Option<&'a str>,
    /// [`Scoper::is_private_above_and_shut`]
    pub is_shut_above: &'a dyn Fn(GlobalId) -> bool,
}

impl Built {
    /// Whether an `unfold … in` that other modules come to see in `g`, or through it, opens more than the line does. `bodies`: [`bodies_of_what_is_built`].
    pub(crate) fn opens_beyond_the_line(
        &self,
        around: Around<'_>,
        g: &Scoped,
        bodies: &[Body],
    ) -> Option<BeyondTheLine> {
        if !self.has_forms && bodies.iter().all(|b| b.unfolds.is_empty()) {
            return None;
        }
        let rule = OfWhatIsBuilt {
            built: self,
            around,
        };
        rule.opens_beyond_the_line(&rule.what_is_shown(g, g.private)?)
    }

    /// Notes what `g` has declared, which was entered as `minted`.
    pub(crate) fn note(
        &mut self,
        globals: &GlobalTable,
        g: &Scoped,
        bodies: Vec<Body>,
        minted: &[(TokIx, GlobalId)],
    ) {
        let mut shut = Vec::new();
        match &g.kind {
            ScopedKind::Mutual(members) => {
                let private = members.iter().filter(|m| g.private || m.private);
                shut.extend(private.flat_map(Scoped::declared_names));
            }
            // (no text can name the value of an `open`)
            ScopedKind::Open { .. } => shut.extend(g.declared_names()),
            _ if g.private => shut.extend(g.declared_names()),
            _ => {}
        }
        let private = minted.iter().filter(|(tok, _)| shut.contains(tok));
        self.private.extend(private.map(|it| it.1));
        self.has_forms |= bodies.iter().any(|b| !b.unfolds.is_empty());
        let unmarked = Sealing::default();
        let (sealing, block) = match &g.kind {
            ScopedKind::Function { .. } => (&g.sealing, false),
            ScopedKind::Mutual(_) => (&g.sealing, true),
            ScopedKind::Open { .. } => (&unmarked, false),
            _ => return,
        };
        #[expect(
            clippy::disallowed_methods,
            reason = "the rows that were just entered for the group: the module's own"
        )]
        let unfolds = |it: &&(TokIx, GlobalId)| globals.get(it.1).kind.may_be_unfolded();
        let declared = Vec::from_iter(minted.iter().filter(unfolds).copied());
        note(&mut self.definitions, &declared, sealing, block, bodies);
    }
}

/// [`bodies_of`] a group that a host has built.
pub(crate) fn bodies_of_what_is_built(g: &Scoped) -> Vec<Body> {
    let mut all = bodies_of(g, matches!(g.kind, ScopedKind::Open { .. }));
    // (a host can mark a whole block private)
    all.iter_mut().for_each(|it| it.private |= g.private);
    all
}

struct OfWhatIsBuilt<'b, 'a> {
    built: &'b Built,
    around: Around<'a>,
}

#[expect(
    clippy::disallowed_methods,
    reason = "of a global that stands in the group's tree, or in that of a group before it: each has a read of the row, whose hash covers the name and the kind"
)]
impl Rule for OfWhatIsBuilt<'_, '_> {
    fn kind_of(&self, g: GlobalId) -> GlobalKind {
        self.around.globals.get(g).kind
    }

    fn name_of(&self, g: GlobalId) -> &str {
        &self.around.globals.get(g).name
    }

    fn is_of_this_file(&self, g: GlobalId) -> bool {
        self.around.globals.file_of(g) == self.around.file
    }

    fn definition(&self, g: GlobalId) -> Option<&Declared> {
        self.built.definitions.get(&g)
    }

    fn is_private(&self, g: GlobalId) -> bool {
        self.built.private.contains(&g)
    }

    fn is_shut_above(&self, g: GlobalId) -> bool {
        (self.around.is_shut_above)(g)
    }

    fn item_named(&self, g: GlobalId) -> NamedItem {
        let home = (self.around.home_of)(g);
        let row = |g| {
            let row = self.around.globals.get(g);
            (&*row.name, row.kind)
        };
        super::found::item_of_its_own_name(home, row, g)
    }

    fn spelled_at(&self, tok: TokIx) -> NamedItem {
        super::found::spelled_at(self.around.toks, tok)
    }
}
