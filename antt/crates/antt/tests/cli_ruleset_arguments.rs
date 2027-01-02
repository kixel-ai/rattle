// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

//! E214: a local ruleset should restrict search to the application on its use line.
mod common;

use std::process::Command;

#[test]
fn arguments_after_an_anonymous_block() {
    let dir = std::env::temp_dir().join(format!("antt-e214-{}", common::unique()));
    std::fs::create_dir(&dir).unwrap();
    let write = |path: &str, body: &str| std::fs::write(dir.join(path), body).unwrap();
    write("antt-project.json", r#"{"name":"lib","src":"."}"#);
    write(
        "Lib.antt",
        "pub mod Base\npub mod Mon\npub mod Props\npub mod App\n",
    );
    write(
        "Base.antt",
        r#"pub data ℕ : Type 0 where
  zero : ℕ
  suc : ℕ → ℕ

infix 4 ◌≡◌
abbrev pub ◌≡◌ {a} : {A : Type a} → A → A → Type a
◌≡◌ {A = A} x y = Path A x y

abbrev pub refl {a} : {A : Type a} → {x : A} → x ≡ x
refl {x = x} = λ i. x
"#,
    );
    write(
        "Mon.antt",
        r#"from lib.Base use ℕ, zero, ◌≡◌, refl

pub record Mon {ℓ} (A : Type ℓ) : Type ℓ where
  pub e : A
  pub op : A → A → A
  pub left : (x : A) → op e x ≡ x

abbrev pub nat : Mon ℕ
nat = record { e = zero; op = λ a b. b; left = λ x. refl }

pub other {ℓ} : {A : Type ℓ} → Mon A → Mon A
other m = m
"#,
    );
    write(
        "Props.antt",
        r#"from lib.Base use ◌≡◌
from lib.Mon use Mon
mod Props {ℓ} {A : Type ℓ} (M : Mon A) where

infixl 7 ◌·◌
pub ◌·◌ : A → A → A
x · y = M.op x y

pub ε : A
ε = M.e

pub ε-left : (x : A) → ε · x ≡ x
unfolding ◌·◌ ε
ε-left x = M.left x
"#,
    );

    for (argument, block, outer, inside, captured) in [
        ("nat", "", false, false, false),
        ("M", "", true, false, false),
        // The inner parameter is gone, but the outer M still names the same variable.
        ("M", " (x : ℕ)", true, false, false),
        ("nat", " (x : ℕ)", false, false, false),
        ("M", " (M : Mon ℕ)", false, true, false),
        ("M", " (M : Mon ℕ)", false, false, true),
    ] {
        let mut text = String::from("from lib.Base use ℕ, ◌≡◌\nfrom lib.Mon use Mon, nat, other\n");
        if outer {
            text.push_str("mod _ (M : Mon ℕ) where\n");
        }
        let pad = if outer { "  " } else { "" };
        text.push_str(&format!("{pad}mod _{block} where\n{pad}  from lib.Props {argument} use ε-left\n{pad}  ruleset r = ε-left\n\n"));
        if !block.is_empty() {
            let val = if block == " (x : ℕ)" { "x" } else { "M.e" };
            text.push_str(&format!("{pad}  keep : ℕ\n{pad}  keep = {val}\n\n"));
        }
        let pad = if inside { "  " } else { pad };
        let m = if captured { "nat" } else { argument };
        for other in [false, true] {
            let at = if other {
                format!("(other {m})")
            } else {
                m.to_owned()
            };
            let source = format!(
                "{text}{pad}p : (x : ℕ) → lib.Props.◌·◌ {at} (lib.Props.ε {at}) x ≡ x\n{pad}p x = search r\n"
            );
            write("App.antt", &source);
            let out = Command::new(common::antt_program())
                .current_dir(&dir)
                .args(["check", "--no-cache", "App.antt"])
                .output()
                .unwrap();
            let said = format!("{}{}", common::said(&out.stdout), common::said(&out.stderr));
            if other && !captured {
                assert_eq!(out.status.code(), Some(1), "{source}{said}");
                assert!(said.contains("NoProofFound"), "{source}{said}");
            } else {
                assert!(out.status.success(), "{source}{said}");
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
