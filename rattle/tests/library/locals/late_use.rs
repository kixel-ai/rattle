// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

use std::cell::Cell;
use std::thread;

struct Loud(u8);

impl Drop for Loud {
    fn drop(&mut self) {
        let late = LOUD.try_with(|it| it.0);
        let _out = std::io::stdout().lock();
        let _err = std::io::stderr().lock();
        println!("{:?} {}", late, late.unwrap_err());
        println!("{:?}", COUNT.try_with(Cell::get));
        eprintln!("finished");
    }
}

thread_local! {
    static LOUD: Loud = Loud(1);
    #[uses(LOUD)]
    static COUNT: Cell<u32> = Cell::new(2);
}

fn main() {
    println!("{:?} {:?}", COUNT.try_with(|count| count.replace(3)), COUNT.try_with(Cell::get));
    thread::spawn(|| {
        println!("{:?}", LOUD.try_with(|it| it.0));
        COUNT.set(5);
        // Register both flags after LOUD. At equal stages they would be destroyed first.
        drop(std::io::stdout().lock());
        drop(std::io::stderr().lock());
    }).join().unwrap();
}
