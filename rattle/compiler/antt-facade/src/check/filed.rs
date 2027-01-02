// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What antt infers in or beneath an axiom's statement may differ from one check to the next. So a check that
//! accepts a folder's axiom takes each module that the check of the whole folders had from that check's files.

use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use antt_elab::session::Cache;
use antt_elab::session::ModuleReport;

use crate::check::BUILT_IN;
use crate::project::Project;

/// Where a check of whole folders lists its modules, in its cache. The last line shows that it is whole.
const LIST: &str = "filed-modules";
const END: &str = ".";

#[derive(Default)]
pub(super) struct Filed {
    modules: BTreeSet<String>,
    caches: Vec<Cache>,
}

impl Filed {
    /// This comes before the check, which writes to `own`. antt prefers a file there, and may not report it.
    pub(super) fn needed_by(project: &Project, own: &Path) -> Result<Filed, String> {
        let axioms = || project.axioms.keys().filter(|it| !is_built_in(&it.module));
        if !project.whole.is_empty() || axioms().next().is_none() {
            return Ok(Filed::default());
        }

        let mut modules = BTreeSet::new();
        for folder in &project.caches {
            modules.extend(
                listed_in(folder)
                    .map_err(|e| format!("cannot read {}: {e}", folder.join(LIST).display()))?,
            );
        }
        if let Some(axiom) = axioms().find(|it| !modules.contains(&it.module)) {
            return Err(refusal(&axiom.module));
        }
        let own = cache(own);
        if let Some(name) = modules.iter().find(|it| own.path_of(it).exists()) {
            return Err(refusal(name));
        }
        let caches = project.caches.iter().map(|it| cache(it)).collect();
        Ok(Filed { modules, caches })
    }

    pub(super) fn were_taken(&self, reports: &[ModuleReport]) -> Result<(), String> {
        for report in reports.iter().filter(|it| self.modules.contains(&it.name)) {
            let is_there =
                |at: &PathBuf| self.caches.iter().any(|it| *at == it.path_of(&report.name));
            let is_taken = report.origin.taken_from_its_file().is_some();
            if !is_taken || !report.checked_file_at.as_ref().is_some_and(is_there) {
                return Err(refusal(&report.name));
            }
        }
        Ok(())
    }
}

/// It keeps those of an earlier check, which may not be reported again.
pub(super) fn add(folder: &Path, names: Vec<String>) -> std::io::Result<()> {
    let own = names.into_iter().filter(|it| !is_built_in(it));
    let earlier = match listed_in(folder) {
        Ok(names) => names,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let all = BTreeSet::from_iter(earlier.into_iter().chain(own));
    let lines = all.iter().map(String::as_str).chain([END]);
    std::fs::write(
        folder.join(LIST),
        String::from_iter(lines.flat_map(|it| [it, "\n"])),
    )
}

fn listed_in(folder: &Path) -> std::io::Result<Vec<String>> {
    let text = std::fs::read_to_string(folder.join(LIST))?;
    let invalid =
        || std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid filed module list");
    let mut lines = text.strip_suffix('\n').ok_or_else(invalid)?.split('\n');
    if lines.next_back() != Some(END) {
        return Err(invalid());
    }
    lines
        .map(|name| {
            if name.is_empty() || name == END {
                Err(invalid())
            } else {
                Ok(name.to_owned())
            }
        })
        .collect()
}

fn cache(folder: &Path) -> Cache {
    let dir = folder.to_path_buf();
    Cache { dir, threads: 0 }
}

fn is_built_in(module: &str) -> bool {
    module.split('.').next() == Some(BUILT_IN)
}

fn refusal(module: &str) -> String {
    format!(
        "an axiom needs `{module}` as the logic step checked it, but `--checked-logic` lacks that, or none was given; remove each step's output and cache, and rebuild every step"
    )
}
