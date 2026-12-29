// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Resolve checked modules to source files without linking the elaborator.
//! The cache uses library names for modules and includes mount aliases in source hashes.

use crate::Failed;
use crate::files::{read, unread};
use antt_text::hash::Sha256;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn valid_atom(part: &str) -> bool {
    !matches!(part, "" | "_" | "deriving")
        && !part.starts_with('?')
        && !part.chars().any(|c| {
            c.is_whitespace() || antt_text::lexer::is_forbidden(c) || ",;(){}⦃⦄\"«»@".contains(c)
        })
}

pub fn valid_name(name: &str) -> bool {
    name.split('.').all(|part| {
        valid_atom(part) && part != "*" && !part.contains(['/', '\\', ':', antt_text::atoms::HOLE])
    })
}

/// Only module segments become paths. A final item may be an operator such as ◌/◌.
/// Core texts can also declare unqualified axioms.
pub fn valid_axiom(name: &str) -> bool {
    use antt_text::atoms;
    let item = match name.rsplit_once('.') {
        Some((module, item)) if valid_name(module) => item,
        Some(_) => return false,
        None => name,
    };
    if atoms::has_a_hole(item) {
        atoms::alternates(item) && atoms::atoms(item).all(valid_atom)
    } else {
        valid_atom(item)
    }
}

/// A JSON object may repeat a key, even with a different escape. Value would
/// keep the last. Count the actual key tokens for this flat schema.
fn unique_keys(text: &str, object: &serde_json::Map<String, Value>) -> bool {
    let mut at = 0;
    let mut keys = 0;
    while let Some(i) = text[at..].find('"') {
        at += i;
        let mut strings = serde_json::Deserializer::from_str(&text[at..]).into_iter::<String>();
        if !matches!(strings.next(), Some(Ok(_))) {
            return false;
        }
        at += strings.byte_offset();
        keys += usize::from(text[at..].trim_start().starts_with(':'));
    }
    keys == object.len()
        + object
            .get("mounts")
            .and_then(Value::as_object)
            .map_or(0, |m| m.len())
}

struct Library {
    src: PathBuf,
    // None for plain dependencies, Some(empty) for child mounts alone.
    first: Option<BTreeSet<String>>,
}

pub struct Sources(BTreeMap<String, Library>);

impl Sources {
    pub fn read(dir: &Path) -> Result<Self, Failed> {
        let mut roots = BTreeMap::new();
        let mut seen = BTreeMap::new();
        let mut aliases = BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(dir) = todo.pop() {
            let dir = dir.canonicalize().map_err(|e| unread(&dir, e))?;
            if seen.contains_key(&dir) {
                continue;
            }
            let file = dir.join("antt-project.json");
            let text = std::io::read_to_string(read(&file)?).map_err(|e| unread(&file, e))?;
            let bad = |why: &str| (2, format!("{file:?}: {why}"));
            let value: Value = serde_json::from_str(&text).map_err(|e| bad(&e.to_string()))?;
            let object = value.as_object().ok_or_else(|| bad("expected a project"))?;
            let keys = [
                "name",
                "src",
                "edition",
                "mounts",
                "axioms",
                "native-extensions",
            ];
            if !unique_keys(&text, object) || object.keys().any(|k| !keys.contains(&k.as_str())) {
                return Err(bad("duplicate or unknown project key"));
            }
            if object.get("edition").is_some_and(|v| v != "1") {
                return Err(bad("unsupported edition"));
            }
            let name = value["name"]
                .as_str()
                .filter(|n| valid_name(n) && !n.contains('.') && *n != "Prim")
                .ok_or_else(|| bad("invalid library name"))?;
            let folder = |v: &Value| {
                v.as_str()
                    .filter(|s| !s.is_empty())
                    .map(|s| dir.join(s))
                    .ok_or_else(|| bad("expected a nonempty folder path"))
            };
            let src = object
                .get("src")
                .map(folder)
                .transpose()?
                .unwrap_or_else(|| dir.join("src"));
            seen.insert(dir.clone(), name.to_owned());
            if roots
                .insert(name.to_owned(), Library { src, first: None })
                .is_some()
            {
                return Err(bad("duplicate library name"));
            }
            if let Some(mounts) = object.get("mounts") {
                let mounts = mounts.as_object().ok_or_else(|| bad("invalid mounts"))?;
                let mut by_path = BTreeMap::<PathBuf, Vec<String>>::new();
                for (at, path) in mounts {
                    if !valid_name(at) {
                        return Err(bad("invalid mount name"));
                    }
                    let path = folder(path)?;
                    let path = path.canonicalize().map_err(|e| unread(&path, e))?;
                    by_path.entry(path.clone()).or_default().push(at.clone());
                    todo.push(path);
                }
                aliases.insert(name.to_owned(), by_path);
            }
            for key in ["axioms", "native-extensions"] {
                if let Some(list) = object.get(key) {
                    let mut names = BTreeSet::new();
                    for item in list
                        .as_array()
                        .ok_or_else(|| bad("expected a list of names"))?
                    {
                        let name = item
                            .as_str()
                            .filter(|s| {
                                if key == "axioms" {
                                    valid_axiom(s)
                                } else {
                                    valid_name(s)
                                }
                            })
                            .ok_or_else(|| bad("invalid name"))?;
                        if !names.insert(name) || (key == "axioms" && !name.contains('.')) {
                            return Err(bad("duplicate or invalid name"));
                        }
                    }
                }
            }
        }
        // A single mount at the dependency's own name is just a dependency.
        // Other paths that begin with this library's own name (or an alias
        // for it) are children, and do not introduce a top-level name.
        for (name, paths) in aliases {
            let own = paths.iter().find(|(path, _)| seen[*path] == name);
            let own = own.map_or_else(|| std::slice::from_ref(&name), |(_, at)| at.as_slice());
            let library = roots.get_mut(&name).expect("read above");
            for (path, places) in &paths {
                if places.len() == 1 && places[0] == seen[path] {
                    continue;
                }
                let first = library.first.get_or_insert_default();
                for at in places {
                    if !own
                        .iter()
                        .any(|p| at.strip_prefix(p).is_some_and(|s| s.starts_with('.')))
                    {
                        first.insert(antt_text::show::first_name(at).to_owned());
                    }
                }
            }
        }
        Ok(Self(roots))
    }

    pub fn verify(&self, module: &str, library: &str, expected: &str) -> Result<(), Failed> {
        let mut parts = module.split('.');
        if !valid_name(module) || parts.next() != Some(library) {
            return Err((1, format!("invalid module or library: {module:?}")));
        }
        let root = self
            .0
            .get(library)
            .ok_or_else(|| (1, format!("no library {library:?} in project")))?;
        let mut at = root.src.clone();
        for part in parts {
            at.push(part);
        }
        let inside = at.join("Lib.antt");
        let file = if module == library {
            inside
        } else {
            let beside = at.with_extension("antt");
            let present = |p: &Path| match p.symlink_metadata() {
                Ok(_) => Ok(true),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(unread(p, e)),
            };
            match (present(&beside)?, present(&inside)?) {
                (true, true) => {
                    return Err((
                        1,
                        format!("{module}: ambiguous sources {beside:?} and {inside:?}"),
                    ));
                }
                (false, true) => inside,
                _ => beside,
            }
        };
        let src = std::io::read_to_string(read(&file)?).map_err(|e| unread(&file, e))?;
        let mut hash = Sha256::new();
        hash.bytes(src.as_bytes());
        let mut source = format!("sha256:{}", hash.finish().to_hex());
        // Match DepGraph::with_what_its_reads_lead_to for source files.
        // The first byte separates these words from every UTF-8 source.
        if let Some(first) = &root.first
            && !src.is_empty()
        {
            let mut hash = Sha256::new();
            hash.bytes(&[b"\xff", format!("{source} {first:?}").as_bytes()].concat());
            source = format!("sha256:{}", hash.finish().to_hex());
        }
        if source != expected {
            return Err((1, format!("{file:?}: source hash differs for {module}")));
        }
        Ok(())
    }
}
