// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! An operator behind a name that is both a type and a module (row E269 of docs/soundness-record.md). The case is that of rattlelang/rattle, commit 14ddfdd60.

use antt_elab::session::{CheckOptions, Checked, MemoryModules, Status, check_with};
fn run_as(files: &[(&str, &str)], module: &str, text: &str) -> Checked {
    let map = files
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let (module, text) = (module.to_string(), text.to_string());
    antt_terms::with_large_stack(move |stack| {
        check_with(
            &text,
            &module,
            &mut MemoryModules(map),
            CheckOptions::on(stack),
        )
    })
}
#[test]
fn a_member_and_a_modules_operator_are_not_told_apart_by_position() {
    const M: &str = "from lib.N use N\n\ninfixl 6 ◌+◌\nabbrev pub ◌+◌ : N → N → N\na + b = a\n";
    let files = [
        (
            "lib",
            "pub mod N\npub mod M\npub mod T\npub mod P\npub mod Q\npub mod Two\npub mod Use\n",
        ),
        ("lib.N", "pub data N : Type 0 where\n  z : N\n  s : N → N\n"),
        ("lib.M", M),
        (
            "lib.T",
            "from lib.N use N\n\npub data M : Type 0 where\n  infixl 6 ◌+◌\n  ◌+◌ : N → N → M\n",
        ),
        ("lib.P", "pub use lib.M\npub from lib.T use M\n"),
        ("lib.Q", "pub use lib.P\n"),
        // two types in one module with a constructor of one spelling: between the arguments the expected type chooses
        (
            "lib.Two",
            "from lib.N use N\n\npub data Two : Type 0 where\n  infixl 6 ◌+◌\n  ◌+◌ : N → N → Two\n\n\
             pub data K : Type 0 where\n  ◌+◌ : N → N → K\n",
        ),
    ];
    let run = |header: &str, body: &str| {
        run_as(
            &files,
            "lib.Use",
            &format!("from lib.N use N\n{header}\n\n{body}"),
        )
    };
    let refused = |header: &str, body: &str| {
        let out = run(header, body);
        let said: Vec<String> = (out.decls.iter())
            .flat_map(|d| d.errors.iter())
            .map(|e| e.message.to_string())
            .collect();
        assert!(
            said.iter().any(|m| m.contains("is a member of `")),
            "{header}: {said:?}"
        );
    };
    let f = |q: &str| format!("f : N → N → N\nf x y = x {q}.+ y\n");
    // the header gives the name to both
    refused("use lib.M\nfrom lib.T use M", &f("M"));
    // another module passes both on
    refused("use lib.P", &f("P.M"));
    refused("use lib.P as R", &f("R.M"));
    refused("use lib.P", &f("lib.P.M"));
    refused("use lib.P", &f("package.lib.P.M"));
    refused("use lib.Q", &f("Q.P.M"));
    refused("use lib.Q.P", &f("P.M"));
    // a named block of this file has the operator, beside the type
    let block = "mod M where\n  infixl 6 ◌+◌\n  abbrev pub ◌+◌ : N → N → N\n  a + b = a\n";
    refused("from lib.T use M", &format!("{block}{}", f("M")));
    let lines = "mod M where\n  pub from lib.M use ◌+◌\n";
    refused("from lib.T use M", &format!("{lines}{}", f("M")));
    // the member covers one of the module's operators of that spelling, though not the first
    refused(
        "from lib.Two use Two, K\nuse lib.Two",
        "f : N → N → K\nf x y = x Two.+ y\n",
    );
    // honest text: the member, the module's operator by its whole name or under another, and a path that brings one of the two
    let admitted = |header: &str, body: &str| {
        for d in &run(header, body).decls {
            assert_eq!(d.status, Status::Admitted, "{}: {:?}", d.name, d.errors);
        }
    };
    admitted(
        "use lib.P\nfrom lib.T use M as TM",
        "g : N → N → TM\ng x y = P.M.◌+◌ x y\n\nh : N → N → N\nh x y = x package.lib.M.+ y\n",
    );
    admitted("use lib.P.M", &f("M"));
    admitted("use lib.P.M as R", &f("R"));
}
