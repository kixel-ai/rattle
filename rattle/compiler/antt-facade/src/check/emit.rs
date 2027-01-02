// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Reproduce the trial's mount graph for AnTT's file-based tools.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use antt_elab::print::Printed;
use antt_elab::project::{self, PROJECT_FILE};
use antt_elab::session::{Archive, FileBelow};
use serde_json::json;

use super::{ABOVE_ALL, Interface, Project, Source, layout};
use crate::pieces::layers::is_set_apart;
use crate::project::JOINER;

pub(super) struct Output {
    directory: PathBuf,
    project: project::Project,
    files: BTreeMap<String, Vec<(String, String)>>,
    wanted: BTreeSet<String>,
    texts: BTreeMap<String, String>,
    step_limit: Option<u64>,
    /// Names the definitions that some texts lack.
    lacks: Option<String>,
}

impl Output {
    pub(super) fn new(directory: &Path, project: &Project) -> Self {
        let mut files = BTreeMap::new();
        let mut wanted = BTreeSet::new();
        for library in &project.libraries {
            match &library.source {
                Source::Files(_) => {
                    let paths = library
                        .files()
                        .map(|(_, file)| (file.path.clone(), file.source.clone()));
                    files.insert(library.name.clone(), paths.collect());
                }
                Source::Interface => {}
                _ if library.name == ABOVE_ALL => {}
                _ => {
                    wanted.insert(library.name.clone());
                    wanted.extend(library.generated().into_keys().map(String::from));
                }
            }
        }
        Self {
            directory: directory.to_owned(),
            project: layout(project),
            files,
            wanted,
            texts: BTreeMap::new(),
            step_limit: project.max_steps,
            lacks: None,
        }
    }

    /// A print has to hold its whole module, unless the check refused something. antt can't print a definition that
    /// it couldn't build, such as a goal's missing answer, and the rest may show the author why it is missing.
    pub(super) fn with_prints(
        mut self,
        prints: Vec<(String, Printed)>,
        has_failed: bool,
    ) -> Result<Self, String> {
        let mut lacks = Vec::new();
        for (name, print) in prints {
            if print.incomplete || !print.read_otherwise.is_empty() {
                let lines = print.text.lines().map(str::trim_start);
                let details = Vec::from_iter(lines.filter(|line| line.starts_with("--")));
                lacks.push(format!(
                    "{name}: incomplete={}, read_otherwise={:?}\n{}",
                    print.incomplete,
                    print.read_otherwise,
                    details.join("\n")
                ));
            }
            if !self.wanted.remove(&name) {
                return Err(format!("unexpected print of {name}"));
            }
            self.texts.insert(name, print.text);
        }
        if !self.wanted.is_empty() {
            return Err(format!("AnTT did not print {:?}", self.wanted));
        }
        if !lacks.is_empty() {
            let lacks = lacks.join("\n");
            if !has_failed {
                return Err(format!("can't emit {lacks}"));
            }
            self.lacks = Some(lacks);
        }
        Ok(self)
    }

    pub(super) fn write(self, interfaces: &[(Arc<Interface>, bool)]) -> Result<(), String> {
        let directory = &self.directory;
        let fail = |error| {
            format!(
                "can't emit AnTT project in {}: {error}",
                directory.display()
            )
        };
        if let Some(parent) = directory.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        fs::create_dir(directory).map_err(fail)?;
        if let Err(error) = self.populate(interfaces) {
            let _ = fs::remove_dir_all(directory);
            return Err(fail(error));
        }
        match &self.lacks {
            Some(lacks) => Err(format!(
                "the AnTT project in {} lacks what AnTT couldn't print of {lacks}",
                directory.display()
            )),
            None => Ok(()),
        }
    }

    fn populate(&self, interfaces: &[(Arc<Interface>, bool)]) -> io::Result<()> {
        let root = self.directory.canonicalize()?;
        // Libraries may mount one another in any order, and themselves.
        let mut paths = Vec::new();
        for library in &self.project.libraries {
            project::check_module_segment(&library.name).map_err(io::Error::other)?;
            paths.push(self.place(&root, library.src().is_some(), &library.name));
        }
        let mut targets = BTreeMap::new();
        for (by, (library, path)) in self.project.libraries.iter().zip(&paths).enumerate() {
            let name = &library.name;
            if name == ABOVE_ALL {
                continue;
            }
            if let Some(src) = library.src() {
                link_folder(path, src)?;
            } else if let Some(files) = self.files.get(name) {
                link_files(path, files)?;
                targets.insert(name.replace(JOINER, "."), path.clone());
            } else if self.texts.contains_key(name) {
                self.write_texts(path, name)?;
                targets.insert(name.replace(JOINER, "."), path.clone());
            } else {
                continue;
            }
            self.manifest(path, name, ".", self.mounts(by, &paths), &self.project.axioms)?;
        }
        write_interfaces(&root, interfaces)?;
        // Import every root, even one which none of the author's proofs happens to mention.
        let mut imports = String::new();
        for (index, at) in targets.keys().enumerate() {
            imports.push_str(&format!("use {at} as Trial{index}\n"));
        }
        fs::create_dir(root.join("src"))?;
        fs::write(root.join("src/Lib.antt"), imports)?;
        // A check of the whole project covers all of each logic library, and unused parts of `seplogic` rest on
        // these. The crate's own libraries don't list them, so a check of one of its files still refuses them.
        let mut axioms = self.project.axioms.clone();
        axioms.extend(["Prim.Axiom.ac", "Prim.Axiom.lem"].map(String::from));
        axioms.sort();
        axioms.dedup();
        self.manifest(&root, "RattleTrial", "src", targets, &axioms)?;
        project::Project::read(&root.join(PROJECT_FILE)).map_err(io::Error::other)?;
        launcher(&root, self.step_limit)
    }

    /// Where a library goes: a folder with a manifest, or an interface file.
    fn place(&self, root: &Path, has_src: bool, name: &str) -> PathBuf {
        if has_src {
            root.join("logic").join(name)
        } else if self.files.contains_key(name) {
            if name.ends_with("-crate-proofs") {
                root.join("proofs")
            } else if name.ends_with("-specs") {
                root.join("specs")
            } else {
                root.join("sources").join(name)
            }
        } else if self.texts.contains_key(name) {
            root.join("generated").join(name)
        } else {
            root.join("interfaces").join(format!("{name}.iantt"))
        }
    }

    /// Writes the printed library `name`, with the modules below it.
    fn write_texts(&self, path: &Path, name: &str) -> io::Result<()> {
        fs::create_dir_all(path)?;
        let prefix = format!("{name}.");
        for (module, text) in &self.texts {
            let file = if name == module {
                path.join("Lib.antt")
            } else if let Some(child) = module.strip_prefix(&prefix) {
                project::check_module_name(child).map_err(io::Error::other)?;
                path.join(child.replace('.', "/")).with_extension("antt")
            } else {
                continue;
            };
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(file, text)?;
        }
        Ok(())
    }

    /// What the project's file of a library mounts. The check tells few of them of the layers of a large module
    /// (`pieces/layers.rs`), but an interface has no such file to list its own layers, so each reader's does.
    fn mounts(&self, by: usize, paths: &[PathBuf]) -> BTreeMap<String, PathBuf> {
        let mut mounts = BTreeMap::new();
        let libraries = &self.project.libraries;
        for &index in &libraries[by].deps {
            if libraries[index].src().is_some() {
                mounts.insert(libraries[index].name.replace(JOINER, "."), paths[index].clone());
            }
        }
        if libraries[by].src().is_none() {
            for (library, path) in libraries.iter().zip(paths) {
                if is_set_apart(&library.name) && library.name != ABOVE_ALL {
                    mounts.insert(library.name.clone(), path.clone());
                }
            }
        }
        for mount in self.project.mounts.iter().filter(|mount| mount.by == by) {
            mounts.insert(mount.at.clone(), paths[mount.library].clone());
        }
        mounts
    }

    fn manifest(
        &self,
        path: &Path,
        name: &str,
        src: &str,
        mounts: BTreeMap<String, PathBuf>,
        axioms: &[String],
    ) -> io::Result<()> {
        fs::create_dir_all(path)?;
        let manifest = json!({
            "name": name, "src": src, "mounts": mounts,
            "native-extensions": self.project.native_extensions,
            "axioms": axioms,
        });
        fs::write(
            path.join(PROJECT_FILE),
            serde_json::to_vec_pretty(&manifest)?,
        )
    }
}

/// Links each file of a library that antt reads from disk. The library may have a project of its own, and antt
/// refuses a second one with the same source root.
fn link_folder(path: &Path, src: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    for entry in fs::read_dir(src)? {
        let source = entry?.path();
        let Some(name) = source.file_name() else {
            continue;
        };
        if fs::metadata(&source)?.is_dir() {
            link_folder(&path.join(name), &source)?;
        } else if source.extension() == Some("antt".as_ref()) {
            symlink(fs::canonicalize(&source)?, path.join(name))?;
        }
    }
    Ok(())
}

/// Links each file to the author's, so that an edit to either is seen. The folder isn't linked whole, since antt
/// refuses a file that no `mod` names, and `proofs/Invariants.antt` is another library's.
fn link_files(path: &Path, files: &[(String, String)]) -> io::Result<()> {
    fs::create_dir_all(path)?;
    for (file, source) in files {
        if file.is_empty() {
            fs::write(path.join("Lib.antt"), "")?;
            continue;
        }
        let file = Path::new(file);
        let is_plain = file.components().all(|part| matches!(part, Component::Normal(_)));
        if !is_plain || file.extension() != Some("antt".as_ref()) || source.is_empty() {
            let message = format!("invalid AnTT source path {}", file.display());
            return Err(io::Error::other(message));
        }
        let dest = path.join(file);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        symlink(fs::canonicalize(source)?, dest)?;
    }
    Ok(())
}

/// A contracts archive holds several libraries. AnTT mounts one root per .iantt.
fn write_interfaces(root: &Path, interfaces: &[(Arc<Interface>, bool)]) -> io::Result<()> {
    let mut libraries = BTreeMap::<_, BTreeMap<_, _>>::new();
    for (archive, _) in interfaces {
        for (module, _) in archive.parts() {
            let name = module.split('.').next().unwrap_or_default().to_owned();
            project::check_module_segment(&name).map_err(io::Error::other)?;
            libraries.entry(name).or_default().insert(module, archive);
        }
    }
    fs::create_dir(root.join("interfaces"))?;
    for (name, modules) in libraries {
        let mut parts = Vec::new();
        for (module, archive) in modules {
            let (len, mut reader) = archive.open(FileBelow::Part(&module))?;
            let mut bytes = Vec::new();
            if reader.read_to_end(&mut bytes)? as u64 != len {
                return Err(io::Error::other(format!(
                    "truncated interface for {module}"
                )));
            }
            parts.push((module, bytes));
        }
        fs::write(
            root.join("interfaces").join(format!("{name}.iantt")),
            antt_elab::interface::written(&name, &parts),
        )?;
    }
    Ok(())
}

/// Only this executable can read its own AnTT interfaces. Limit the trust opt-in to this launcher.
fn launcher(root: &Path, step_limit: Option<u64>) -> io::Result<()> {
    let bin = root.join("bin");
    fs::create_dir(&bin)?;
    symlink(std::env::current_exe()?, bin.join("rattle"))?;
    let path = bin.join("antt");
    let limit = step_limit.map_or(String::new(), |it| format!(" --step-limit {it}"));
    let script = format!(
        r#"#!/bin/sh
case "$1" in
    check|report|type|nf|print) set -- "$@" --interfaces{limit} ;;
    info|tokens) set -- "$@"{limit} ;;
esac
exec "$(dirname "$0")/rattle" antt "$@"
"#
    );
    fs::write(&path, script)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}
