// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Which goals are data.

use antt_values::globals::{Con, Data, Field};
use antt_values::term::Terms;
use antt_values::{Cx, DataId, Lenv, Machine, Node, RecId, Run, Scope, Tm, Val, View};

/// Whether the type is data with no statement in it: a universe; a record of such, or a function into such; a data type with no index and
/// no path, with two constructors or a field, all of whose fields are recursive or such.
/// Its head is computed; its parts are taken at sight, and what lies too deep counts as data.
pub fn is_plainly_data(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    let ty = m.former(ty);
    at_sight(m, cx, ty, &mut 64)
}

/// Whether it is, or is a sum or a variable, or a record or a type of one constructor of which a field is, at any depth; or a function into such.
pub fn holds_data(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    in_a_part(m, cx, ty, false, &mut 64)
}

/// The same, where these count too: a type that is stuck and not sealed, a path between types, a type with indices, paths or recursion.
pub fn may_hold_data(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    in_a_part(m, cx, ty, true, &mut 64)
}

fn under_its_arguments(m: &mut Machine, mut cx: Cx, mut ty: Val) -> (Cx, Val) {
    loop {
        ty = m.former(ty);
        let View::Pi(..) = m.view(ty) else {
            return (cx, ty);
        };
        let (dom, x);
        dom = m.pi_dom(ty);
        (cx, x) = m.assume(cx, dom);
        ty = m.pi_cod(ty, x);
    }
}

/// Whether it is a universe; a record or a data type of which a field is, at any depth; or a function into such, or a path in such.
pub fn holds_types(m: &mut Machine, cx: Cx, ty: Val, left: &mut u32) -> bool {
    m.meter.probe();
    let (mut cx, ty) = under_its_arguments(m, cx, ty);
    let Some(less) = left.checked_sub(1) else {
        return true;
    };
    *left = less;
    let mut any = |m: &mut Machine, mut at: Scope, tele: &[Tm], own: &dyn Fn(usize) -> bool| {
        let mut cx = cx;
        tele.iter().enumerate().any(|(k, &field)| {
            let field = m.eval_in(at, field);
            let found = !own(k) && holds_types(m, cx, field, left);
            let x;
            (cx, x) = m.assume(cx, field);
            at = m.push_on(at, x);
            found
        })
    };
    if let Some((at, tele, _)) = m.record_fields(ty) {
        return any(m, at, tele, &|_| false);
    }
    match m.view(ty) {
        View::Type(_) => true,
        View::Ext(1, ..) => {
            let dims = m.new_dims(cx.depth, ty);
            let family = m.family(ty, dims);
            cx = m.assume(cx, Val::INTERVAL).0;
            holds_types(m, cx, family, left)
        }
        View::Data(d, sort, lv, params) if m.data(d).info().plain => {
            let (data, at) = (m.data(d), m.push_all(Scope::empty(lv), params.iter()));
            let mut all = data.cons.iter().zip(&data.info().cons);
            all.any(|(con, it)| {
                con.sort == sort && any(m, at, &it.fields, &|k| it.recs[k].is_some())
            })
        }
        _ => false,
    }
}

fn in_a_part(m: &mut Machine, cx: Cx, ty: Val, wide: bool, left: &mut u32) -> bool {
    m.meter.probe();
    let (mut cx, ty) = under_its_arguments(m, cx, ty);
    let (mut at, fields) = match (m.record_fields(ty), m.view(ty)) {
        (Some((at, tele, _)), _) => (at, tele),
        (_, View::Var(_)) => return true,
        (_, View::Data(d, sort, lv, params)) if m.data(d).info().plain => {
            let data = m.data(d);
            let all = data.cons.iter().zip(&data.info().cons);
            match Vec::from_iter(all.filter(|it| it.0.sort == sort))[..] {
                [(_, one)] if one.recs.iter().all(Option::is_none) => {
                    (m.push_all(Scope::empty(lv), params.iter()), &one.fields[..])
                }
                [_, _, ..] => return true,
                [_] if wide => return true,
                _ => return at_sight(m, cx, ty, left),
            }
        }
        (_, View::Data(..)) if wide => return true,
        (_, View::Ext(1, ..)) if wide => return holds_types(m, cx, ty, left),
        (_, View::Rigid(..)) => return at_sight(m, cx, ty, left),
        _ if wide && ty.stuck() => return true,
        _ => return at_sight(m, cx, ty, left),
    };
    let Some(less) = left.checked_sub(1) else {
        return true;
    };
    *left = less;
    fields.iter().any(|&field| {
        let field = m.eval_in(at, field);
        let found = in_a_part(m, cx, field, wide, left);
        let x;
        (cx, x) = m.assume(cx, field);
        at = m.push_on(at, x);
        found
    })
}

/// `is_plainly_data`, as far as it shows without running a match.
fn at_sight(m: &mut Machine, mut cx: Cx, ty: Val, left: &mut u32) -> bool {
    m.meter.probe();
    let mut ty = m.open(ty);
    while let View::Call(d, ..) = m.view(ty) {
        let Some(mut body) = m.body_text(d, cx.held()) else {
            return false;
        };
        while let Node::Lam(_, of) | Node::App(of, _) = m.node(body) {
            body = of;
        }
        let stands_for = matches!(
            m.node(body),
            Node::Def(..)
                | Node::Data(..)
                | Node::Record(..)
                | Node::Pi(..)
                | Node::RecTy(..)
                | Node::Type(_)
        );
        if !stands_for || *left == 0 {
            return stands_for;
        }
        *left -= 1;
        ty = m.step(ty);
        ty = m.open(ty);
    }
    let Some(less) = left.checked_sub(1).filter(|_| !ty.waits()) else {
        return !ty.waits();
    };
    *left = less;
    let mut each =
        |m: &mut Machine, mut at: Scope, tele: &[Tm], recursive: &dyn Fn(usize) -> bool| {
            let mut cx = cx;
            tele.iter().enumerate().all(|(k, &field)| {
                let field = m.eval_in(at, field);
                let plain = recursive(k) || at_sight(m, cx, field, left);
                let x;
                (cx, x) = m.assume(cx, field);
                at = m.push_on(at, x);
                plain
            })
        };
    if let Some((at, tele, _)) = m.record_fields(ty) {
        return !tele.is_empty() && each(m, at, tele, &|_| false);
    }
    match m.view(ty) {
        View::Type(_) => true,
        View::Pi(_, cod) => {
            let dom = m.pi_dom(ty);
            let dom = m.force(dom);
            if matches!(m.view(dom), View::CofSort | View::ProofSort(_)) {
                return false;
            }
            let x;
            (cx, x) = m.assume(cx, dom);
            let end = m.pi_cod(ty, x);
            // (binders that are written in a row are one part)
            *left += u32::from(matches!(m.node(cod), Node::Pi(..)));
            at_sight(m, cx, end, left)
        }
        View::Data(d, sort, lv, params) if m.data(d).info().plain => {
            let (data, at) = (m.data(d), m.push_all(Scope::empty(lv), params.iter()));
            let cons = Vec::from_iter(
                data.cons
                    .iter()
                    .zip(&data.info().cons)
                    .filter(|it| it.0.sort == sort),
            );
            (cons.len() > 1 || cons.iter().any(|it| !it.0.fields.is_empty()))
                && (cons.iter())
                    .all(|(_, info)| each(m, at, &info.fields, &|k| info.recs[k].is_some()))
        }
        _ => false,
    }
}

/// Node budget for `of_level` when memoizing confirmed `data` and `record` types.
/// Failing closed on exhaustion keeps classification bounded and sound.
const STATEMENT_BUDGET: u32 = 512;

/// Memoization and active induction hypotheses for one `of_level` traversal.
#[derive(Default)]
struct Seen<'h> {
    /// Confirmed `(d, sort, lv, params, is_set)`: `is_set == false` means hProp (hence also hSet);
    /// `is_set == true` means hSet only. Entries are inserted only after confirmation and truncated
    /// when leaving an `Elim` branch that introduced induction hypotheses.
    data: Vec<(DataId, u32, Lenv, Run<'h>, bool)>,
    /// Confirmed `(r, lv, params, is_set)`.
    records: Vec<(RecId, Lenv, Run<'h>, bool)>,
    /// Induction-hypothesis variables `(var_level, doms, ih_set)` of enclosing stuck `Elim`s.
    /// An IH proved at `ih_set` satisfies `cur_set` only when `!ih_set || cur_set` (every hProp is
    /// an hSet, never the converse) and applied to `doms` arguments.
    ihs: Vec<(u32, u32, bool)>,
}

/// Whether it shows that it has one element at most: a path with both ends in a set, an empty type,
/// a propositional truncation, an indexed propositional family, a stuck eliminator whose branches
/// are all statements, or records of and functions into such. Sealed types (such as `ℤ`) are
/// refused because an opaque `View::Rigid` may stand for arbitrary data or higher types.
pub fn is_plainly_a_statement(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    let mut seen = Seen::default();
    of_level(
        m,
        cx,
        ty,
        (false, false, false),
        &mut STATEMENT_BUDGET.clone(),
        &mut seen,
    )
}

/// `is_plainly_a_statement`, as far as it shows without running a match.
pub fn is_a_statement_at_sight(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    let mut seen = Seen::default();
    of_level(m, cx, ty, (false, true, false), &mut 256, &mut seen)
}

/// The same with no path and no family: η makes its elements equal.
pub fn has_one_element_at_sight(m: &mut Machine, cx: Cx, ty: Val) -> bool {
    let mut seen = Seen::default();
    of_level(m, cx, ty, (false, true, true), &mut 64, &mut seen)
}

/// A 1-dimensional propositional truncation: one unindexed sort with a path constructor
/// `squash : (x y : D params) → (i : 𝕀) → D params [i = 0 ↦ x | i = 1 ↦ y]`.
///
/// Soundness: `λ x y i. squash x y i` (swapping `x` and `y` if the endpoints are reversed) directly
/// inhabits `IsProp (D params) = (x y : D params) → Path (D params) x y`, so `D params` has at
/// most one element up to path (and is therefore also a set) for any `params`.
fn truncates(terms: &Terms, data: &Data) -> bool {
    let bare = |it: &Field| {
        matches!(
            it,
            Field::Rec {
                doms,
                sort: 0,
                indices,
                ..
            } if doms.is_empty() && indices.is_empty()
        )
    };
    let endpoint = |face: Tm| -> Option<bool> {
        let Node::Eq(a, b) = terms.node(face) else {
            return None;
        };
        let is_i = |t| terms.var(t) == Some(0);
        let side = |t| match terms.node(t) {
            Node::Zero => Some(false),
            Node::One => Some(true),
            _ => None,
        };
        if is_i(a) {
            side(b)
        } else if is_i(b) {
            side(a)
        } else {
            None
        }
    };
    let joins = |c: &Con| {
        if c.dims != 1 || c.fields.len() != 2 || c.boundary.len() != 2 || !c.fields.iter().all(bare)
        {
            return false;
        }
        let (Some(s0), Some(s1)) = (endpoint(c.boundary[0][0]), endpoint(c.boundary[1][0])) else {
            return false;
        };
        let ends = [terms.var(c.boundary[0][1]), terms.var(c.boundary[1][1])];
        s0 != s1 && (ends == [Some(1), Some(2)] || ends == [Some(2), Some(1)])
    };
    data.sorts.len() == 1 && data.sorts[0].indices.is_empty() && data.cons.iter().any(joins)
}

/// All sorts of `data` reachable from `sort` through recursive fields (`Field::Rec`).
fn reachable_sorts(data: &Data, sort: u32) -> Vec<bool> {
    let mut reachable = vec![false; data.sorts.len()];
    reachable[sort as usize] = true;
    let mut changed = true;
    while changed {
        changed = false;
        for (con, info) in data.cons.iter().zip(&data.info().cons) {
            if !reachable[con.sort as usize] {
                continue;
            }
            for rec in info.recs.iter().flatten() {
                if !reachable[rec.sort as usize] {
                    reachable[rec.sort as usize] = true;
                    changed = true;
                }
            }
        }
    }
    reachable
}

/// Soundness of stuck `Elim` (possibly applied to `extra_args`):
///
/// Require every constructor of `data` to have `dims == 0` (no path constructors, so every
/// canonical value is built from a point constructor).
/// - When `extra_args` is empty: we prove by simultaneous structural induction over all sorts of
///   `data` reachable from `sort` that every branch satisfies `of_level` at the same `set` level.
///   Recursive calls in a branch are represented by fresh IH variables `(ih_lvl, rec.doms, set)`,
///   which may only be used at `cur_set` with `!set || cur_set` (an hProp IH is also an hSet; an
///   hSet IH is never treated as an hProp) and applied to `rec.doms` arguments.
/// - When `extra_args` is non-empty: we require `data.info().plain` (no indices, so branch target
///   types match) and a scrutinee-independent motive `λ _. ...` (so `extra_args` have identical
///   types in every branch). We do NOT trust IH variables here, because `extra_args` are fixed
///   rather than universally quantified (a recursive call could flip an extra argument to a
///   data-returning case, e.g., `f zero true = Unit; f zero false = ℕ; f (suc n) b = f n (not b)`).
fn elim_of_level<'h>(
    m: &mut Machine<'h>,
    cx: Cx,
    (sort, cases, extra_args): (u32, Val, &[Val]),
    (set, at_sight, by_eta): (bool, bool, bool),
    left: &mut u32,
    seen: &mut Seen<'h>,
) -> bool {
    let part = m.elim_part(cases, Some(sort));
    let d = DataId(m.aux(part));
    let data = m.data(d);
    if data.cons.iter().any(|c| c.dims > 0) {
        return false;
    }
    let parts = m.parts(part);
    let lv = Lenv::of(parts.get(0));
    let shared = parts.from(2);
    let (np, ns, nc) = (data.params.len(), data.sorts.len(), data.cons.len());
    if shared.len() != np + ns + nc {
        return false;
    }
    let params = shared.to(np);
    let check_sorts = if !extra_args.is_empty() {
        if !data.info().plain {
            return false;
        }
        let motive = m.open(shared.get(np + sort as usize));
        let View::Lam(_, body) = m.view(motive) else {
            return false;
        };
        if m.terms.mentions(body, 0, 1) {
            return false;
        }
        let mut only = vec![false; ns];
        only[sort as usize] = true;
        only
    } else {
        reachable_sorts(data, sort)
    };
    let trust_ih = extra_args.is_empty();
    for c_idx in 0..nc {
        let data = m.data(d);
        let con = &data.cons[c_idx];
        if !check_sorts[con.sort as usize] {
            continue;
        }
        let plain = data.info().plain;
        let info = &data.info().cons[c_idx];
        let mut at = m.push_all(Scope::empty(lv), params.iter());
        let mut bcx = cx;
        let mut args = Vec::with_capacity(info.fields.len() * 2);
        let (ih_mark, data_mark, rec_mark) = (seen.ihs.len(), seen.data.len(), seen.records.len());
        for (k, &field_tm) in info.fields.iter().enumerate() {
            let field_ty = m.eval_in(at, field_tm);
            let (next_cx, v) = m.assume_so(bcx, field_ty, false);
            bcx = next_cx;
            at = m.push_on(at, v);
            args.push(v);
            if let Some(rec) = &info.recs[k] {
                let ih_ty = if plain && rec.doms == 0 {
                    m.apps(shared.get(np + rec.sort as usize), [v])
                } else {
                    let zero = m.level_nat(0);
                    m.universe_at(zero)
                };
                let ih_lvl = bcx.depth;
                let (next_cx, ih) = m.assume_so(bcx, ih_ty, false);
                bcx = next_cx;
                args.push(ih);
                if trust_ih {
                    seen.ihs.push((ih_lvl, rec.doms, set));
                }
            }
        }
        let method = shared.get(np + ns + c_idx);
        let mut branch = m.apps(method, args);
        if !extra_args.is_empty() {
            branch = m.apps(branch, extra_args.iter().copied());
        }
        let added_ih = seen.ihs.len() > ih_mark;
        let ok = of_level(m, bcx, branch, (set, at_sight, by_eta), left, seen);
        seen.ihs.truncate(ih_mark);
        if added_ih {
            seen.data.truncate(data_mark);
            seen.records.truncate(rec_mark);
        }
        if !ok {
            return false;
        }
    }
    true
}

/// `set`: or that its paths have.
fn of_level<'h>(
    m: &mut Machine<'h>,
    mut cx: Cx,
    ty: Val,
    (set, at_sight, by_eta): (bool, bool, bool),
    left: &mut u32,
    seen: &mut Seen<'h>,
) -> bool {
    m.meter.probe();
    let Some(less) = left.checked_sub(1) else {
        return false;
    };
    *left = less;
    let ty = if at_sight { m.open(ty) } else { m.former(ty) };
    if let (true, View::Call(d, ..)) = (at_sight, m.view(ty)) {
        let Some(mut body) = m.body_text(d, cx.held()) else {
            return false;
        };
        while let Node::Lam(_, of) | Node::App(of, _) | Node::Let(_, _, of) = m.node(body) {
            body = of;
        }
        use Node::{Data, Def, Ext, Pi, RecTy, Record};
        return matches!(
            m.node(body),
            Def(..) | Data(..) | Record(..) | Pi(..) | RecTy(..) | Ext(..)
        ) && {
            let ty = m.step(ty);
            of_level(m, cx, ty, (set, at_sight, by_eta), left, seen)
        };
    }
    if !at_sight && !by_eta {
        if let View::Var(lvl) = m.view(ty)
            && seen
                .ihs
                .iter()
                .any(|&(v, doms, ih_set)| v == lvl && doms == 0 && (!ih_set || set))
        {
            return true;
        }
    }
    let mut each = |m: &mut Machine<'h>,
                    (mut at, set),
                    tele: &[Tm],
                    seen: &mut Seen<'h>,
                    own: &dyn Fn(usize) -> bool| {
        let mut cx = cx;
        tele.iter().enumerate().all(|(k, &field)| {
            let field = m.eval_in(at, field);
            let plain = own(k) || of_level(m, cx, field, (set, at_sight, by_eta), left, seen);
            let x;
            (cx, x) = m.assume(cx, field);
            at = m.push_on(at, x);
            plain
        })
    };
    if let Some((at, tele, _)) = m.record_fields(ty) {
        if let View::Record(r, lv, params) = m.view(ty) {
            if seen
                .records
                .iter()
                .any(|it| it.0 == r && it.1 == lv && it.2.same(params) && (!it.3 || set))
            {
                return true;
            }
            let ok = each(m, (at, set), tele, seen, &|_| false);
            if ok {
                seen.records.push((r, lv, params, set));
            }
            return ok;
        }
        return each(m, (at, set), tele, seen, &|_| false);
    }
    match m.view(ty) {
        View::Pi(dom, _) if !matches!(m.node(dom), Node::PrfSort(_)) => {
            let (dom, x);
            dom = m.pi_dom(ty);
            (cx, x) = m.assume(cx, dom);
            let end = m.pi_cod(ty, x);
            of_level(m, cx, end, (set, at_sight, by_eta), left, seen)
        }
        View::Ext(1, _, faces) if !by_eta => {
            let holds = |m: &mut Machine, r| {
                let none = Scope::empty(Lenv::NONE);
                (faces.iter()).any(|face| m.eval_with(none, &[r], face[0]) == Val::TOP)
            };
            let ends = holds(m, Val::ZERO) && holds(m, Val::ONE);
            let dims = m.new_dims(cx.depth, ty);
            let family = m.family(ty, dims);
            cx = m.assume(cx, Val::INTERVAL).0;
            ends && of_level(m, cx, family, (true, at_sight, by_eta), left, seen)
        }
        View::Data(d, sort, lv, args) => {
            let data = m.data(d);
            let params = args.to(data.params.len());
            if seen.data.iter().any(|it| {
                it.0 == d && it.1 == sort && it.2 == lv && it.3.same(params) && (!it.4 || set)
            }) {
                return true;
            }
            // Propositional truncation (1-dim squash HIT): hProp (hence also hSet) for any params.
            if !by_eta && truncates(m.terms, data) {
                seen.data.push((d, sort, lv, params, false));
                return true;
            }
            if data.info().plain {
                let at = m.push_all(Scope::empty(lv), params.iter());
                let empty_sort = !data.cons.iter().any(|c| c.sort == sort);
                // (an empty sort beside one that has constructors has no η)
                if empty_sort && (!by_eta || data.cons.is_empty()) {
                    seen.data.push((d, sort, lv, params, false));
                    return true;
                }
                if set {
                    // Soundness for plain (0-dim, unindexed) mutual data types: the sorts
                    // reachable from `sort` via `Field::Rec` form a closed mutual inductive
                    // family. If every non-recursive field of every constructor of every reachable
                    // sort is a set (and Π into a set is a set by funext), then by simultaneous
                    // structural induction every reachable sort — including `sort` — is a set.
                    let reachable = reachable_sorts(data, sort);
                    let ok = data
                        .cons
                        .iter()
                        .zip(&data.info().cons)
                        .filter(|(con, _)| reachable[con.sort as usize])
                        .all(|(_, it)| {
                            each(m, (at, true), &it.fields, seen, &|k| it.recs[k].is_some())
                        });
                    if ok {
                        for (s, &r) in reachable.iter().enumerate() {
                            if r {
                                seen.data.push((d, s as u32, lv, params, true));
                            }
                        }
                    }
                    return ok;
                }
                return false;
            }
            // Indexed propositional family over sets whose indices separate its constructors and
            // determine every non-statement, non-recursive field. Sound both at sight and after
            // unfolding a computed predicate (e.g. `InRange`, `IsSignedWord`).
            if !by_eta && data.sorts.len() == 1 {
                let terms = m.terms;
                let at = m.push_all(Scope::empty(lv), params.iter());
                let cons = &data.cons;
                let cap = less.min(64);
                let apart = |a: usize, b: usize| are_apart(terms, &cons[a].indices, &cons[b].indices);
                let small = |all: &[Tm]| all.iter().all(|&t| u32::from(terms.weight(t)) <= cap);
                let ok = cons.len() <= cap as usize
                    && cons.iter().all(|it| it.dims == 0 && small(&it.indices))
                    && (0..cons.len()).all(|a| (0..a).all(|b| apart(a, b)))
                    && each(m, (at, true), &data.sorts[0].indices, seen, &|_| false)
                    && cons.iter().zip(&data.info().cons).all(|(con, it)| {
                        let later = |k| it.recs[k + 1..].iter().filter(|it| it.is_none()).count();
                        let told = |k| tells(terms, &con.indices, later(k) as u32);
                        each(m, (at, false), &it.fields, seen, &|k| {
                            it.recs[k].is_some() || told(k)
                        })
                    });
                if ok {
                    seen.data.push((d, sort, lv, params, false));
                }
                return ok;
            }
            false
        }
        View::Elim(sort, _, cases, _) if !at_sight && !by_eta => {
            elim_of_level(m, cx, (sort, cases, &[]), (set, at_sight, by_eta), left, seen)
        }
        View::App(..) if !at_sight && !by_eta => {
            let mut head = ty;
            let mut chunks = Vec::new();
            while let View::App(f, args) = m.view(head) {
                chunks.push(args);
                head = m.former(f);
            }
            match m.view(head) {
                View::Var(lvl) => {
                    let arity: usize = chunks.iter().map(|r| r.len()).sum();
                    seen.ihs.iter().any(|&(v, doms, ih_set)| {
                        v == lvl && doms as usize == arity && (!ih_set || set)
                    })
                }
                View::Elim(sort, _, cases, _) => {
                    let extra: Vec<Val> = chunks
                        .into_iter()
                        .rev()
                        .flat_map(|r| r.iter())
                        .collect();
                    elim_of_level(
                        m,
                        cx,
                        (sort, cases, &extra),
                        (set, at_sight, by_eta),
                        left,
                        seen,
                    )
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// At some place they have other constructors.
fn are_apart(terms: &Terms, these: &[Tm], those: &[Tm]) -> bool {
    let mut work = Vec::from_iter(these.iter().zip(those));
    while let Some((&a, &b)) = work.pop() {
        match (terms.node(a), terms.node(b)) {
            (Node::Con(c, xs), Node::Con(d, ys)) if c == d => work.extend(xs.iter().zip(ys)),
            (Node::Nat(a), Node::Nat(b)) if a != b => return true,
            (Node::Con(..), Node::Con(..))
            | (Node::Nat(0), Node::Con(_, [_]))
            | (Node::Con(_, [_]), Node::Nat(0)) => return true,
            _ => {}
        }
    }
    false
}

/// The variable stands in them under constructors alone.
fn tells(terms: &Terms, all: &[Tm], x: u32) -> bool {
    let mut work = all.to_vec();
    while let Some(t) = work.pop() {
        match terms.node(t) {
            Node::Con(_, parts) => work.extend(parts),
            _ if terms.var(t) == Some(x) => return true,
            _ => {}
        }
    }
    false
}
