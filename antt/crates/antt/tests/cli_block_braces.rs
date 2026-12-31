// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What a brace with no type is on the first line of a named block, and on a file's own: a level where its letters say so, and else refused, since the text
//! may mean a hypothesis, which would be lost.

mod common;

use std::process::Command;

fn check(brace: &str, the_files: bool) -> (Option<i32>, String) {
    let text = match the_files {
        // (its other names are read on the lines below it)
        true => format!(
            "mod Lib {} where\n\ndata ⊥ : Type 0 where\n\nabbrev claim : ⊥ → ⊥\nclaim x = x\n",
            brace.replace("⊥", "Type 0")
        ),
        false => format!(
            "data ⊥ : Type 0 where\n\nmod Block {brace} where\n  abbrev claim : ⊥ → ⊥\n  claim x = x\n"
        ),
    };
    let dir = option_env!("CARGO_TARGET_TMPDIR")
        .map_or_else(std::env::temp_dir, std::path::PathBuf::from)
        .join(format!("antt-block-braces-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let project = r#"{"name": "l", "src": "."}"#;
    common::write(dir.join("antt-project.json"), project).expect("a file");
    let file = dir.join("Lib.antt");
    common::write(&file, text).expect("a file");
    let out = Command::new(common::antt_program())
        .args(["check", "--no-cache"])
        .arg(&file)
        .output()
        .expect("antt runs");
    let _ = std::fs::remove_dir_all(&dir);
    let all = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.code(),
        all + &String::from_utf8_lossy(&out.stderr),
    )
}

#[test]
fn a_brace_is_a_level_only_by_its_letters_or_its_bound() {
    for brace in [
        "{ℓ}",
        "{ℓ'}",
        "{ℓA ℓB}",
        "{𝓁}",
        "{κ}",
        "{μ₁ ν'}",
        "{h ≥ 0}",
        "{h₁ ≥ 0}",
        "{h : ⊥}",
        "{h₁ : ⊥}",
    ] {
        for the_files in [false, true] {
            let (code, all) = check(brace, the_files);
            assert_eq!(code, Some(0), "{brace}: {all}");
        }
    }
    for brace in ["{h}", "{u}", "{h₁}", "{hφ}", "{φ}", "{κs}", "{ℓ h}"] {
        for (the_files, says) in [
            (false, "ambiguous first opening of a named block"),
            (true, "ambiguous `mod` line of a file"),
        ] {
            let (code, all) = check(brace, the_files);
            assert!(code == Some(1) && all.contains(says), "{brace}: {all}");
        }
    }
}
