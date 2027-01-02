// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

//! Refuses a pattern that seems to compare with a constant or a literal, but binds a variable.

use antt_elab::plugin::Refusal;
use antt_elab::session::entry::BoundBy;
use antt_elab::session::entry::Built;
use antt_elab::session::entry::PatternVariable;
use antt_elab::span::Span;

use super::Replay;
use super::name;

/// The library with the definitions of a crate's constants, structs and enums, which clauses name as `types.LIMIT`.
const VALUES: &str = "types";

const SUFFIXES: [&str; 14] = [
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64",
];

impl<'t> Replay<'_, '_, '_, 't> {
    /// `texts` is where the authors' text with a pattern lies. antt gives no warning, since it doesn't know the code's
    /// constants and literals.
    pub(super) fn check_matches(&mut self, built: &Built<'t>, texts: &[(Span, u32)]) -> Result<(), Refusal> {
        if texts.is_empty() {
            return Ok(());
        }

        // The compiler's own patterns lie in none.
        let imports = &self.module.authors_imports;
        let text_at = |at: Span| texts.iter().find(|(text, _)| text.covers(at));
        let mut variables = built.pattern_variables(&self.names).into_iter();
        let value = variables.find(|it| {
            let Some((_, snippet)) = text_at(it.at).filter(|_| may_seem_a_value(it.by)) else {
                return false;
            };
            reads_as_a_value(&it.name)
                || self.module.constants.contains(&*it.name)
                || imports.bring(*snippet, &it.name)
                || self.is_of_the_crate(&it.name, it.at)
        });
        value.map_or(Ok(()), |PatternVariable { at, name, .. }| {
            let message = format!(
                "`{name}` would match anything in a pattern; compare with it by `≡`, write a variant's path, \
                 put spaces around an operator, or rename a variable"
            );
            Err(Refusal::new(at, message))
        })
    }

    /// Whether the crate's `types` has this name, such as a type's. One in a module is `window-N`. That is asked only
    /// of a capital, since `Point-head` is a part of `Point`'s definition. It lacks most private constants, and all that
    /// aren't scalars, so those come from [`Module::refuse_in_patterns`](crate::Module::refuse_in_patterns).
    fn is_of_the_crate(&mut self, spelling: &str, at: Span) -> bool {
        let Ok(alone) = name(spelling, at) else {
            return false;
        };
        let module = self.module;
        let used = module.used.iter();
        let mut values = used.filter(|it| it.names().last().is_some_and(|last| last == VALUES));
        values.any(|values| {
            let import = module.imports.get(values);
            import.is_some_and(|import| {
                !self.filling.named(import, &alone).is_empty()
                    || spelling.starts_with(char::is_uppercase) && self.is_in_a_module(import, spelling)
            })
        })
    }

    fn is_in_a_module(&mut self, import: &str, spelling: &str) -> bool {
        let Some(Ok(exports)) = self.filling.import(import) else {
            return false;
        };
        let above = |whole: &str| whole.strip_suffix(spelling).is_some_and(|it| it.ends_with('-'));
        exports.names.iter().any(|it| above(&it.spelling))
    }
}

/// An induction hypothesis, or a `{x}` that names an implicit argument, only looks like a name.
fn may_seem_a_value(by: BoundBy) -> bool {
    !matches!(by, BoundBy::Pun | BoundBy::Hypothesis)
}

/// Like `LIMIT`, `-1`, `1u8`, `'a'`, `u8::MAX`, `x∷[]`, `n+1` and a macro's `$name`. antt takes each for one name.
fn reads_as_a_value(name: &str) -> bool {
    let positive = name.strip_prefix('-').unwrap_or(name);
    let is_quoted = name.len() > 2 && name.starts_with('\'') && name.ends_with('\'');
    is_in_capitals(positive)
        || is_a_number(positive)
        || is_a_signed_literal(name)
        || is_quoted
        || name.contains("::")
        || joins_two(name)
        || name.len() > 1 && name.starts_with('$')
}

/// `-0x80`, `-0b101`, `-0o17` and `-b'a'` are literals with a sign, which antt takes for one name. So is every name
/// that starts with `-` and then a digit or `b'`.
fn is_a_signed_literal(name: &str) -> bool {
    match name.strip_prefix('-') {
        Some(rest) => rest.starts_with(|it: char| it.is_ascii_digit()) || rest.starts_with("b'"),
        None => false,
    }
}

/// A single capital is as likely a variable, also with a prime or an index. `MAX-1` is one name.
fn is_in_capitals(name: &str) -> bool {
    let is_index = |it: char| matches!(it, '\'' | '′' | '₀'..='₉');
    let name = name.trim_end_matches(is_index);
    let is_in_one = |it: char| it.is_uppercase() || it.is_ascii_digit() || it == '_' || it == '-';
    let begins_one = name.starts_with(char::is_uppercase);
    name.chars().nth(1).is_some() && begins_one && name.chars().all(is_in_one)
}

/// An operator without spaces around it is a part of the name. A `-` joins words too, unless a number follows.
fn joins_two(name: &str) -> bool {
    let subtracts = matches!(name.rsplit_once('-'), Some((first, last)) if !first.is_empty() && is_a_number(last));
    subtracts || name.contains(['∷', '+', '*']) && name.chars().count() > 1
}

/// `0<n` and `2n` are good names for variables.
fn is_a_number(name: &str) -> bool {
    let digits = SUFFIXES.iter().find_map(|it| name.strip_suffix(it)).unwrap_or(name);
    let begins_one = digits.starts_with(|it: char| it.is_ascii_digit());
    begins_one && digits.replace('_', "").parse::<f64>().is_ok()
}
