// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! A checkout identity for tools that invoke antt. Unlike the kernel cache key it is
//! independent of build flags, target and toolchain. See rattle/bazel/hash_sources.sh.

#[path = "../antt-bytes/src/hash.rs"]
#[allow(dead_code, clippy::wrong_self_convention)]
mod hash;

use std::path::Path;

fn sha256_by_the_cpu(_: &mut [u32; 8], _: &[[u8; 64]]) -> bool {
    false
}

fn collect(root: &Path, path: &Path, lines: &mut Vec<String>) {
    if path.is_dir() {
        for file in path.read_dir().unwrap() {
            collect(root, &file.unwrap().path(), lines);
        }
    } else if path.ends_with("Cargo.toml")
        || path.ends_with("Cargo.lock")
        || matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("rs" | "antt")
        )
    {
        let mut h = hash::Sha256::new();
        h.update(&std::fs::read(path).unwrap());
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        lines.push(format!("{}  {relative}\n", h.finish().to_hex()));
    }
}

fn main() {
    let here = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let root = here.parent().unwrap().parent().unwrap();
    let mut lines = Vec::new();
    for part in ["crates", "kernels", "Cargo.toml", "Cargo.lock"] {
        let path = root.join(part);
        println!("cargo:rerun-if-changed={}", path.display());
        collect(root, &path, &mut lines);
    }
    lines.sort();
    let mut h = hash::Sha256::new();
    h.update(lines.concat().as_bytes());
    println!("cargo:rustc-env=ANTT_TREE_HASH={}", h.finish().to_hex());
}
