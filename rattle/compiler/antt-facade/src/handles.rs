// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! antt's numbers for the locations in generated modules.
//!
//! antt's cache keeps a module under a hash of all that it holds, these numbers included. A host's location
//! ids may shift with any edit, so each definition's numbers start from a hash of its name instead.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;
use std::hash::Hasher;
use std::mem;
use std::sync::Arc;

use crate::module::Bytes;
use crate::module::Definition;
use crate::module::Module;
use crate::report::{LocationId, UNDEFINED};
use antt_elab::span::Handle;

/// Only the AnTT wire protocol needs an unplaced handle. Host ids never enter this namespace.
pub(crate) const UNPLACED: Handle = Handle(1);

pub(crate) fn handle(id: Option<LocationId>) -> Handle {
    id.map_or(UNPLACED, |id| Handle(id.0))
}

#[derive(Default)]
pub(crate) struct Handles {
    /// The location id of each number that is taken.
    taken: HashMap<u32, LocationId>,
    /// The location id of what an author wrote in a definition, by the definition's number.
    written: HashMap<u32, LocationId>,
}

impl Handles {
    /// Replaces the location ids in a module that has its path.
    pub(crate) fn number(&mut self, module: &mut Module) {
        let (mut moved, path) = (BTreeMap::<u32, Vec<u32>>::new(), &module.path);
        for definition in &mut module.definitions {
            let mut next = start_for(&(path, &definition.name));
            let written = written_in(definition);
            definition.location_id = definition
                .location_id
                .map(|id| LocationId(self.take(&mut next, id)));
            if let Some(location_id) = written {
                self.written
                    .insert(handle(definition.location_id).0, location_id);
            }
            definition.relocate_snippets(|location_id| {
                let handle = self.take(&mut next, location_id);
                moved.entry(location_id.0).or_default().push(handle);
                LocationId(handle)
            });
        }

        for (location_id, name) in mem::take(&mut module.withheld) {
            let handles = moved.get(&location_id).into_iter().flatten();
            let withheld = handles.map(|&handle| (handle, name.clone()));
            module.withheld.extend(withheld);
        }

        let imports = Arc::make_mut(&mut module.authors_imports);
        imports.relocate(&moved, |location_id, import| {
            self.take(&mut start_for(&(path, import)), LocationId(location_id))
        });
    }

    pub(crate) fn location_id(&self, handle: u32) -> Option<LocationId> {
        self.taken.get(&handle).copied()
    }

    pub(crate) fn written_in(&self, definition: u32) -> Option<LocationId> {
        self.written.get(&definition).copied()
    }

    /// Takes the first free number from `next` on.
    fn take(&mut self, next: &mut u32, location_id: LocationId) -> u32 {
        loop {
            let handle = *next;
            *next = next.wrapping_add(1);
            if handle != UNPLACED.0
                && handle != UNDEFINED.0
                && let Entry::Vacant(free) = self.taken.entry(handle)
            {
                free.insert(location_id);
                return handle;
            }
        }
    }
}

/// Its only snippet. If it has several, it is the nearest place itself.
fn written_in(definition: &Definition) -> Option<LocationId> {
    let own = definition.location_id?;
    let mut snippets = definition.snippet_ids();
    let only = snippets.next()?;
    Some(if snippets.next().is_some() {
        own
    } else {
        LocationId(only)
    })
}

fn start_for(names: &impl Hash) -> u32 {
    let mut bytes = Bytes::default();
    names.hash(&mut bytes);
    bytes.finish() as u32
}
