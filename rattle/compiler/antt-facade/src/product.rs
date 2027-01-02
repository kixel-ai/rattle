// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! The form of a term, from antt's parser alone.

use std::ops::Range;

use antt_elab::cst::Cst;
use antt_elab::cst::Decl;
use antt_elab::cst::Expr;
use antt_elab::cst::Item;
use antt_elab::cst::LamBinder;
use antt_elab::layout::layout;
use antt_elab::parse::parse;
use antt_elab::token::ESCAPE_OPEN;
use antt_elab::token::TokIx;
use antt_elab::token::lex;
use antt_terms::StackBudget;

use crate::Error;
use crate::stacks::on_large_stack;

const PREFIX: &str = "it =\n ";

/// antt's parser reads only files, so a term is read as a definition's body. Each line gains a space,
/// since one at column 0 would start another definition.
pub(crate) fn as_file(term: &str) -> String {
    format!("{PREFIX}{}", term.replace('\n', "\n "))
}

/// Whether a name in the term may have this in it. One with an escape isn't spelled as it is written.
pub(crate) fn may_spell(term: &str, part: &str) -> bool {
    term.contains(part) || term.contains(ESCAPE_OPEN)
}

/// Where in the term an offset in that file is.
fn in_term(file: &str, offset: u32) -> usize {
    let before = file.bytes().take(offset as usize).skip(PREFIX.len());
    before.filter(|byte| *byte != b'\n').count()
}

/// The parts of `λ variable. A × B × ..`. The body is split at each outermost `×`, whatever
/// other operators it has. A text of another form has no factors.
#[derive(Default)]
pub struct Product {
    variable: String,
    factors: Vec<Factor>,
}

struct Factor {
    /// The name that it starts with, or else empty.
    head: String,
    bytes: Range<usize>,
}

impl Product {
    pub fn new(text: &str) -> Product {
        let file = as_file(text);
        on_large_stack(move |stack| read(&file, stack).unwrap_or_default())
    }

    pub fn variable(&self) -> &str {
        &self.variable
    }

    pub fn count(&self) -> usize {
        self.factors.len()
    }

    pub fn head(&self, index: usize) -> &str {
        &self.factors[index].head
    }

    pub fn start(&self, index: usize) -> usize {
        self.factors[index].bytes.start
    }

    pub fn end(&self, index: usize) -> usize {
        self.factors[index].bytes.end
    }
}

/// Whether any λ binds this name at a different argument position. A pattern consumes one
/// argument, however many names it binds. An annotated group of names consumes one per name.
pub fn binds_elsewhere(text: &str, name: &str, position: usize) -> Result<bool, Error> {
    let file = as_file(text);
    let name = name.to_string();
    on_large_stack(move |stack| {
        let bad =
            |error: antt_elab::error::SyntaxError| Error::without_location(error.render(&file));
        let tokens = layout(&file, lex(&file).map_err(bad)?).map_err(bad)?;
        let tree = parse(&file, &tokens, stack).map_err(bad)?;
        let mut parts = Vec::new();
        for expr in tree.exprs() {
            let Expr::Lam { binders, .. } = expr else {
                continue;
            };
            let mut at = 0;
            for binder in binders {
                let misplaced = |token| at != position && tokens.text(&file, token) == name;
                match binder {
                    LamBinder::Name(token) | LamBinder::Underscore(token) => {
                        if misplaced(*token) {
                            return Ok(true);
                        }
                    }
                    LamBinder::Implicit { name, rename, .. } => {
                        if misplaced(rename.map_or(*name, |(_, local)| local)) {
                            return Ok(true);
                        }
                    }
                    LamBinder::Typed(typed) => {
                        for &token in &typed.names {
                            if at != position && tokens.text(&file, token) == name {
                                return Ok(true);
                            }
                            at += 1;
                        }
                        continue;
                    }
                    LamBinder::Tuple { elems, .. } => parts.extend(elems.iter().copied()),
                    LamBinder::Record { fields, .. } => parts.extend(fields.iter().map(|f| f.val)),
                    LamBinder::Annotated { pat, .. } => parts.extend(pat.parts()),
                }
                // Walk nested patterns without recursing on the parser thread's stack.
                while let Some(part) = parts.pop() {
                    match tree.expr(part) {
                        Expr::Seq(items) => match &items[..] {
                            [Item::Name(token) | Item::Underscore(token)] => {
                                if misplaced(*token) {
                                    return Ok(true);
                                }
                            }
                            [Item::Paren { inner, .. }] => parts.push(*inner),
                            [Item::Tuple { elems, .. }] => parts.extend(elems.iter().copied()),
                            [Item::RecordLit { fields, .. }] => {
                                parts.extend(fields.iter().map(|f| f.val))
                            }
                            _ => {
                                return Err(Error::without_location(
                                    "unknown lambda pattern".into(),
                                ));
                            }
                        },
                        _ => {
                            return Err(Error::without_location("expected a lambda pattern".into()));
                        }
                    }
                }
                at += 1;
            }
        }
        Ok(false)
    })
}

/// The Rattle FFI accepts a boolean. Only a successful check can clear a spec.
pub fn misplaced_or_invalid(text: &str, name: &str, position: usize) -> bool {
    binds_elsewhere(text, name, position).unwrap_or(true)
}

fn read(file: &str, stack: StackBudget) -> Option<Product> {
    let tokens = layout(file, lex(file).ok()?).ok()?;
    let tree = parse(file, &tokens, stack).ok()?;
    let span = |token: TokIx| tokens.toks[token.0 as usize].span;

    let [only] = tree.file[..] else {
        return None;
    };
    let Decl::Def { body, wh: None, .. } = tree.decl(only) else {
        return None;
    };
    let Expr::Lam { binders, body, .. } = tree.expr(*body) else {
        return None;
    };
    let ([LamBinder::Name(variable)], Expr::Seq(items)) = (binders.as_slice(), tree.expr(*body))
    else {
        return None;
    };

    // A later factor could mention such a binder.
    if items
        .iter()
        .any(|item| matches!(item, Item::SigmaBinder { .. }))
    {
        return None;
    }

    let mut factors = Vec::new();
    for items in items.split(|item| matches!(item, Item::Times(_))) {
        let (first, last) = (
            tree.item_toks(items.first()?).0,
            tree.item_toks(items.last()?).1,
        );
        factors.push(Factor {
            head: head(&tree, items)
                .map_or("", |name| tokens.text(file, name))
                .to_string(),
            bytes: in_term(file, span(first).start)..in_term(file, span(last).end),
        });
    }
    Some(Product {
        variable: tokens.text(file, *variable).to_string(),
        factors,
    })
}

fn head<'c>(tree: &'c Cst, mut items: &'c [Item]) -> Option<TokIx> {
    while let [Item::Paren { inner, .. }] = items
        && let Expr::Seq(inner) = tree.expr(*inner)
        && !inner.iter().any(|item| matches!(item, Item::Times(_)))
    {
        items = inner;
    }

    match items {
        [Item::Name(name), ..] => Some(*name),
        _ => None,
    }
}
