// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! antt's own tactics. They get what a plug-in's tactic gets: `tests/calls.rs` compiles these files as a crate of its own,
//! so all that they name of the rest is public.

pub(crate) mod fields;
pub(crate) mod iff;
pub(crate) mod int;
pub(crate) mod linear;
pub(crate) mod roles;
pub(crate) mod rules;

pub(crate) mod assumption;
pub(crate) mod cc;
pub(crate) mod grind;
pub(crate) mod grw;
pub(crate) mod hlevel;
pub(crate) mod omega;
pub(crate) mod reify;
pub(crate) mod rw;
pub(crate) mod search;
pub(crate) mod simp;

use crate::{Given, Made, Res, Tc};

// (each tactic's public entry runs in `Tc::by_spelling`)
macro_rules! by_spelling {
    ($($tactic:ident($($flag:ident)?)),*) => {$(
        pub fn $tactic(tc: &mut Tc, given: Given $(, $flag: bool)?) -> Res<Made> {
            tc.by_spelling(|tc| $tactic::$tactic(tc, given $(, $flag)?))
        }
    )*};
}
by_spelling!(cc(), grw(), hlevel());
by_spelling!(omega(), reify(), rw(back), simp());

/// Check the original goal, before the tactic enters any of its binders. A
/// successful search is not permission to choose data, even inside first_of.
fn proof(tc: &mut Tc, advice: &'static str, run: impl FnOnce(&mut Tc) -> Res<Made>) -> Res<Made> {
    tc.by_spelling(|tc| {
        let (cx, goal) = (tc.cx, tc.goal);
        if !(tc.is_a_statement(cx, goal) || antt_refiner::is_plainly_a_statement(tc.m, cx, goal)) {
            Err(crate::No::in_words(tc.name_at, advice))
        } else {
            run(tc)
        }
    })
}

pub fn search(tc: &mut Tc, given: Given) -> Res<Made> {
    proof(
        tc,
        "the goal may carry data. Write the witness or use `choose_search`",
        |tc| search::search(tc, given),
    )
}

pub fn assumption(tc: &mut Tc, given: Given) -> Res<Made> {
    proof(
        tc,
        "the goal may carry data. Write the witness or use `choose_assumption`",
        |tc| assumption::assumption(tc, given),
    )
}

pub fn grind(tc: &mut Tc, given: Given, ground: bool) -> Res<Made> {
    let advice = if ground {
        "the goal may carry data. Write the witness or use `choose_grind_qf`"
    } else {
        "the goal may carry data. Write the witness or use `choose_grind`"
    };
    proof(tc, advice, |tc| grind::grind(tc, given, ground))
}

pub fn choose_grind(tc: &mut Tc, given: Given, ground: bool) -> Res<Made> {
    tc.asked_to_choose = true;
    tc.by_spelling(|tc| grind::grind(tc, given, ground))
}

pub fn choose_search(tc: &mut Tc, given: Given) -> Res<Made> {
    tc.asked_to_choose = true;
    tc.by_spelling(|tc| search::search(tc, given))
}

pub fn choose_assumption(tc: &mut Tc, given: Given) -> Res<Made> {
    tc.asked_to_choose = true;
    tc.by_spelling(|tc| assumption::assumption(tc, given))
}

pub use {grind::OPTIONS as OF_GRIND, search::OPTIONS as OF_SEARCH};

/// The prelude's lemmas that tactics name by themselves, beside the theorems of arithmetic.
pub fn lemmas_named() -> impl Iterator<Item = String> {
    let levels = hlevel::LEVELS.map(|it| format!("Prim.Derive.{it}"));
    levels
        .into_iter()
        .chain(grind::FOR_PROPOSITIONS.map(String::from))
}

/// What these files add to the handle.
pub(crate) mod added {
    pub use super::hlevel::{leads::Leading as _, shape::Shapes as _};
    pub use super::rw::{Conditions as _, open::Opens as _};
    pub use super::search::{fit::Records as _, seeker::Formers as _};
    pub use super::simp::{Closes as _, apply::Applies as _, rounds::Carries as _};
    pub use super::{iff::Converses as _, omega::kit::Numerals as _, rules::ReadsRules as _};
}
