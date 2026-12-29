// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! The terms that a host can generate.

use std::hash::Hash;
use std::hash::Hasher;
use std::mem;

use crate::levels::Level;
use crate::levels::Levels;
use crate::project::Path;

use crate::packer::PackError;
use crate::report::LocationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LevelIdx(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeBruijnIdx(pub u32);

/// A term of the surface language, so antt infers its implicit arguments.
///
/// Cloning and comparing recurse, so they are only for a node without its children.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Term {
    /// An item that a module exports, which may be this one.
    Global(Path, String),
    /// The same, at these further levels.
    GlobalAt(Path, String, Levels),
    /// A bound variable. The outermost binder is number 0, in a definition's type and again in its body.
    /// A binder named `_` counts too, though no snippet can name it.
    Local(LevelIdx),
    /// The same, where the innermost binder is number 0.
    Innermost(DeBruijnIdx),
    /// The innermost variable of this name.
    Variable(String),
    Number(u128),
    Apply(Box<Term>, Box<Term>),
    Lambda(String, Box<Term>),
    Pi(String, Box<Term>, Box<Term>),
    Let(String, Box<Term>, Box<Term>),
    /// `let instance _ = value in body`, which binds a variable.
    LetInstance(Box<Term>, Box<Term>),
    /// No field is in scope in another's type.
    RecordType(Fields),
    /// A record type whose fields are binders for the later fields' types.
    Telescope(Fields),
    Record(Fields),
    Project(Box<Term>, String),
    Pair(Box<Term>, Box<Term>),
    /// The first, unless it is or applies a global that another module doesn't export.
    OrElse(Box<Term>, Box<Term>),
    Snippet(Snippet),
    /// A call of one of antt's tactics, with its list.
    Tactic(String, Fields),
    /// A function by cases. Each field is a constructor of this module, and its λs bind the
    /// constructor's arguments. A definition that is one, under its λs, may call itself on those.
    Cases(Path, Fields),
    /// `Type n`
    Universe(u32),
    /// `Type (𝓁 + n)`, in a module that takes a level.
    UniverseAboveLevel(u32),
    UniverseAt(Level),
    /// A number that tells levels apart. The logic's is 0, `n` is `n + 1`, and a further level `m` has
    /// the variable `m-number`, which a definition takes implicitly if it needs it.
    LevelNumber(Level),
    /// `Type _`, where a body or a later argument decides it.
    UniverseOfBody,
    /// `Type κ`, in a definition whose sort is the next form, or whose body ends in this one.
    OwnUniverse,
    /// `Type ((κ ⊔ 𝓁) + 1)`, which gives a declared record a level parameter `κ` of its own.
    UniverseAboveBothLevels,
    /// `⦃name : domain⦄ → codomain`. With an empty name it binds no variable. Only that kind may
    /// come before a declaration's parameters.
    InstancePi(String, Box<Term>, Box<Term>),
    /// The type of a declared record's field `f`, such that `r.x` also finds `r.f.x`.
    Opened(Box<Term>),

    // These two may only be a definition's whole body, after its λs.
    /// A data type, whose parameters are those λs. Each field is a constructor and its type.
    Data(Fields),
    /// A declared record, likewise. Its fields are binders for the later fields' types.
    Declared(Fields),

    /// A child that [`Preorder::finish`] replaces. A check refuses any that is left.
    #[default]
    Missing,
}

impl Term {
    pub fn own_universe() -> Term {
        Term::OwnUniverse
    }

    pub fn universe_above_both_levels() -> Term {
        Term::UniverseAboveBothLevels
    }

    pub fn universe_of_body() -> Term {
        Term::UniverseOfBody
    }

    pub fn global(module: Path, item: &str) -> Term {
        Term::Global(module, item.to_string())
    }

    pub fn global_at(module: Path, item: &str, levels: Levels) -> Term {
        Term::GlobalAt(module, item.to_string(), levels)
    }

    pub fn snippet_for_host(text: &str, column: usize, id: u32, level: &str) -> Term {
        Self::snippet(text, column, Some(LocationId(id)), level)
    }

    /// A term that an author wrote, starting at `column`.
    pub fn snippet(
        text: &str,
        column: usize,
        location_id: Option<LocationId>,
        level: &str,
    ) -> Term {
        Term::Snippet(Snippet {
            text: text.to_string(),
            column: column.try_into().expect("a column fits in 32 bits"),
            location_id,
            level: level.to_string(),
        })
    }

    pub fn number(high: u64, low: u64) -> Term {
        Term::Number(u128::from(high) << 64 | u128::from(low))
    }

    pub fn variable(name: &str) -> Term {
        Term::Variable(name.to_string())
    }

    pub fn apply(function: Term, argument: Term) -> Term {
        Term::Apply(function.into(), argument.into())
    }

    pub fn lambda(name: &str, body: Term) -> Term {
        Term::Lambda(name.to_string(), body.into())
    }

    pub fn pi(name: &str, domain: Term, codomain: Term) -> Term {
        Term::Pi(name.to_string(), domain.into(), codomain.into())
    }

    pub fn let_in(name: &str, value: Term, body: Term) -> Term {
        Term::Let(name.to_string(), value.into(), body.into())
    }

    pub fn let_instance(value: Term, body: Term) -> Term {
        Term::LetInstance(value.into(), body.into())
    }

    pub fn project(record: Term, field: &str) -> Term {
        Term::Project(record.into(), field.to_string())
    }

    pub fn or_else(first: Term, second: Term) -> Term {
        Term::OrElse(first.into(), second.into())
    }

    pub fn pair(first: Term, second: Term) -> Term {
        Term::Pair(first.into(), second.into())
    }

    pub fn instance_pi(name: &str, domain: Term, codomain: Term) -> Term {
        Term::InstancePi(name.to_string(), domain.into(), codomain.into())
    }

    pub fn tactic(name: &str, fields: Fields) -> Term {
        Term::Tactic(name.to_string(), fields)
    }

    pub fn cases(module: Path, fields: Fields) -> Term {
        Term::Cases(module, fields)
    }

    pub fn opened(ty: Term) -> Term {
        Term::Opened(ty.into())
    }

    pub(crate) fn child_count(&self) -> usize {
        match self {
            Term::Global(..)
            | Term::GlobalAt(..)
            | Term::UniverseAt(_)
            | Term::LevelNumber(_)
            | Term::Local(_)
            | Term::Innermost(_)
            | Term::Variable(_)
            | Term::Number(_)
            | Term::Snippet(_)
            | Term::Universe(_)
            | Term::UniverseAboveLevel(_)
            | Term::UniverseOfBody
            | Term::OwnUniverse
            | Term::UniverseAboveBothLevels
            | Term::Missing => 0,
            Term::Lambda(..) | Term::Project(..) | Term::Opened(_) => 1,
            Term::Apply(..)
            | Term::Pi(..)
            | Term::InstancePi(..)
            | Term::Let(..)
            | Term::LetInstance(..)
            | Term::Pair(..)
            | Term::OrElse(..) => 2,
            Term::RecordType(fields)
            | Term::Telescope(fields)
            | Term::Record(fields)
            | Term::Tactic(_, fields)
            | Term::Cases(_, fields)
            | Term::Data(fields)
            | Term::Declared(fields) => fields.0.len(),
        }
    }

    pub(crate) fn children_mut(&mut self) -> impl Iterator<Item = &mut Term> {
        let (boxed, fields) = match self {
            Term::Global(..)
            | Term::GlobalAt(..)
            | Term::UniverseAt(_)
            | Term::LevelNumber(_)
            | Term::Local(_)
            | Term::Innermost(_)
            | Term::Variable(_)
            | Term::Number(_)
            | Term::Snippet(_)
            | Term::Universe(_)
            | Term::UniverseAboveLevel(_)
            | Term::UniverseOfBody
            | Term::OwnUniverse
            | Term::UniverseAboveBothLevels
            | Term::Missing => ([None, None], None),
            Term::Lambda(_, only) | Term::Project(only, _) | Term::Opened(only) => {
                ([Some(only), None], None)
            }
            Term::Apply(first, second)
            | Term::Pi(_, first, second)
            | Term::InstancePi(_, first, second)
            | Term::Let(_, first, second)
            | Term::LetInstance(first, second)
            | Term::Pair(first, second)
            | Term::OrElse(first, second) => ([Some(first), Some(second)], None),
            Term::RecordType(fields)
            | Term::Telescope(fields)
            | Term::Record(fields)
            | Term::Tactic(_, fields)
            | Term::Cases(_, fields)
            | Term::Data(fields)
            | Term::Declared(fields) => ([None, None], Some(&mut fields.0)),
        };
        let boxed = boxed.into_iter().flatten().map(|child| &mut **child);
        boxed.chain(fields.into_iter().flatten().map(|(_, child)| child))
    }

    /// Takes the children that have children too.
    fn take_branches(&mut self) -> impl Iterator<Item = Term> {
        self.children_mut().filter_map(|child| {
            let is_branch = child.children_mut().next().is_some();
            is_branch.then(|| mem::take(child))
        })
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let mut pending = Vec::from_iter(self.take_branches());
        while let Some(mut term) = pending.pop() {
            pending.extend(term.take_branches());
        }
    }
}

/// Writes what a derived impl would.
impl Hash for Term {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // A name to hash and then a term. Either may be absent.
        let mut pending = vec![(None::<&String>, Some(self))];

        while let Some((label, term)) = pending.pop() {
            label.inspect(|label| label.hash(state));
            let Some(term) = term else { continue };

            mem::discriminant(term).hash(state);
            if let Term::Lambda(name, _)
            | Term::Pi(name, ..)
            | Term::InstancePi(name, ..)
            | Term::Let(name, ..)
            | Term::Tactic(name, _) = term
            {
                name.hash(state);
            }
            if let Term::Cases(module, _) = term {
                module.hash(state);
            }

            match term {
                Term::Global(module, item) => (module, item).hash(state),
                Term::GlobalAt(module, item, levels) => (module, item, levels).hash(state),
                Term::UniverseAt(level) | Term::LevelNumber(level) => level.hash(state),
                Term::Local(number) => number.hash(state),
                Term::Innermost(number) => number.hash(state),
                Term::Variable(name) => name.hash(state),
                Term::Number(number) => number.hash(state),
                Term::Snippet(snippet) => snippet.hash(state),
                Term::Universe(level) | Term::UniverseAboveLevel(level) => level.hash(state),
                Term::UniverseOfBody
                | Term::OwnUniverse
                | Term::UniverseAboveBothLevels
                | Term::Missing => {}
                Term::Lambda(_, only) | Term::Opened(only) => pending.push((None, Some(only))),
                Term::Project(record, field) => {
                    pending.extend([(Some(field), None), (None, Some(&**record))])
                }
                Term::Apply(first, second)
                | Term::Pi(_, first, second)
                | Term::InstancePi(_, first, second)
                | Term::Let(_, first, second)
                | Term::LetInstance(first, second)
                | Term::Pair(first, second)
                | Term::OrElse(first, second) => {
                    pending.extend([(None, Some(&**second)), (None, Some(&**first))])
                }
                Term::RecordType(Fields(fields, _))
                | Term::Telescope(Fields(fields, _))
                | Term::Record(Fields(fields, _))
                | Term::Tactic(_, Fields(fields, _))
                | Term::Cases(_, Fields(fields, _))
                | Term::Data(Fields(fields, _))
                | Term::Declared(Fields(fields, _)) => {
                    fields.len().hash(state);
                    let fields = fields.iter().rev();
                    pending.extend(fields.map(|(name, term)| (Some(name), Some(term))));
                }
            }
        }
    }
}

/// A term that a host sends one node at a time, each before its children.
#[derive(Default)]
pub struct Preorder(Vec<Term>);

impl Preorder {
    /// The nodes that follow replace its children.
    pub fn push(&mut self, node: Term) {
        self.0.push(node);
    }

    pub fn finish(self) -> Result<Term, PackError> {
        let mut later = Vec::new();
        for mut node in self.0.into_iter().rev() {
            if matches!(node, Term::Missing) {
                return Err(PackError::MissingNode);
            }
            for child in node.children_mut() {
                *child = later.pop().ok_or(PackError::MissingNode)?;
            }
            later.push(node);
        }
        <[Term; 1]>::try_from(later)
            .map(|[only]| only)
            .map_err(|_| PackError::Arity)
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Fields(pub(crate) Vec<(String, Term)>, pub(crate) Vec<usize>);

impl Fields {
    /// A real name takes priority even when sent after the anonymous field.
    pub fn push(&mut self, name: &str, term: Term) {
        let position = self.0.len();
        if name.is_empty() {
            self.1.push(position);
            self.0.push((self.fresh(position), term));
        } else {
            self.0.push((name.to_owned(), term));
            if name.starts_with("unnamed-")
                && let Some(&old) = self.1.iter().find(|&&i| self.0[i].0 == name)
            {
                self.0[old].0 = self.fresh(old);
            }
        }
    }

    fn fresh(&self, position: usize) -> String {
        let mut label = format!("unnamed-{}", position + 1);
        while self.0.iter().any(|(existing, _)| *existing == label) {
            label.push('_');
        }
        label
    }
}

#[derive(Clone, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Snippet {
    pub(crate) text: String,
    pub(crate) column: u32,
    pub(crate) location_id: Option<LocationId>,
    /// What it calls its module's level. If this is empty, it can't name it.
    pub(crate) level: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_labels_keep_their_spelling_on_either_side_of_a_synthesized_name() {
        let mut fields = Fields::default();
        for name in ["unnamed-2", "", "unnamed-2_"] {
            fields.push(name, Term::Number(0));
        }
        let labels: Vec<_> = fields.0.iter().map(|it| it.0.as_str()).collect();
        assert_eq!(labels, ["unnamed-2", "unnamed-2__", "unnamed-2_"]);
    }
}
