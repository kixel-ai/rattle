// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

#![deny(unstable_name_collisions)]

trait LimitedPush {
    fn try_push(&mut self, value: u8) -> Result<(), u8>;
}

impl LimitedPush for Vec<u8> {
    fn try_push(&mut self, value: u8) -> Result<(), u8> {
        if self.len() >= 1 {
            return Err(value);
        }
        self.push(value);
        Ok(())
    }
}

fn hidden(list: &mut Vec<u8>) {
    let _ = list.try_push(2);
}

fn through_trait(list: &mut Vec<u8>) {
    let _ = LimitedPush::try_push(list, 2);
}

/// The trait isn't implemented for this one.
fn unrelated(list: &mut Vec<u16>) {
    let _ = list.try_push(2);
}

mod without_trait {
    fn unrelated(list: &mut Vec<u8>) {
        let _ = list.try_push(2);
    }
}
