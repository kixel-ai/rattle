// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Reads the bytes that a definition computes to.

use antt_elab::items::Datum;
use antt_elab::items::KernelItems;
use antt_terms::ErrorKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComputeError {
    Rejected,
    OutOfBounds(usize),
    /// It would take more than the session's limits allow.
    Limit(String),
    Evaluation(String),
    Malformed(String),
    Overflow,
}

impl std::fmt::Display for ComputeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected => f.write_str("the project was refused"),
            Self::OutOfBounds(index) => write!(f, "no computation at index {index}"),
            Self::Limit(message) | Self::Evaluation(message) => f.write_str(message),
            Self::Malformed(name) => write!(f, "`{name}` does not compute to bytes"),
            Self::Overflow => f.write_str("a computed byte is out of range"),
        }
    }
}

/// The definition has the type `Option (List ℕ)`. Only a complete list terminated by the nullary constructor is a value.
pub(crate) fn bytes_of(items: KernelItems<'_>, name: &str) -> Result<Vec<u8>, ComputeError> {
    let mut nodes = items
        .value(name)
        .map_err(|error| match error.kind {
            ErrorKind::ResourceLimit => ComputeError::Limit(error.for_the_command()),
            _ => ComputeError::Evaluation(error.for_the_command()),
        })?
        .into_iter();
    let Some(Datum::Constructor { fields: 1, .. }) = nodes.next() else {
        return Err(ComputeError::Malformed(name.to_string()));
    };

    let mut bytes = Vec::new();
    loop {
        match nodes.next() {
            Some(Datum::Constructor { fields: 2, .. }) => bytes.push(next_byte(&mut nodes)?),
            Some(Datum::Constructor { fields: 0, .. }) if nodes.next().is_none() => return Ok(bytes),
            _ => return Err(ComputeError::Malformed(name.to_string())),
        }
    }
}

/// A number may be `suc`s around `zero` or a literal.
fn next_byte(nodes: &mut impl Iterator<Item = Datum>) -> Result<u8, ComputeError> {
    let mut added = 0u8;
    loop {
        match nodes.next() {
            Some(Datum::Constructor { fields: 1, .. }) => {
                added = added.checked_add(1).ok_or(ComputeError::Overflow)?
            }
            Some(Datum::Constructor { fields: 0, .. }) => return Ok(added),
            Some(Datum::Literal { extension: "nat", bytes }) => {
                if bytes.len() > 1 {
                    return Err(ComputeError::Overflow);
                }
                return added
                    .checked_add(bytes.first().copied().unwrap_or(0))
                    .ok_or(ComputeError::Overflow);
            }
            _ => return Err(ComputeError::Malformed("computed byte".to_string())),
        }
    }
}
