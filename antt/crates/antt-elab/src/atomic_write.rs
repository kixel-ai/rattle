// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Writing a cache file whole or not at all: [`write_atomic`].

/// Write `bytes` to `path` whole or not at all: a temporary beside it that this call alone made
/// ([`write_temporary_beside`]), renamed into place, so a concurrent reader never sees a torn file
/// and no two writers ever write one temporary. A write or rename that fails (a full disk, a
/// directory that cannot be written) takes its temporary away again; one left by a process that
/// died mid-write is swept when a later `antt check DIR` starts.
pub(crate) fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(antt_second_reading)]
    if crate::second_reading::the_cache_is_shut() {
        return Ok(());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = write_temporary_beside(path, bytes, now)?;
    let renamed = std::fs::rename(&tmp, path);
    if renamed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    renamed
}

/// How many names [`write_temporary_beside`] tries before it gives the write up.
pub(crate) const TEMPORARY_NAMES_TRIED: u32 = 16;

/// Make a NEW file beside `path` holding `bytes` and return its name,
/// `<path>.tmp.<process id>.<number in hex>`: the number is `first` (the
/// caller's clock, in nanoseconds) or, while that name is taken, the next,
/// [`TEMPORARY_NAMES_TRIED`] tries in all. `create_new` makes the operating system refuse a name
/// that exists, so no two writers ever write one temporary, even with equal process ids (two
/// threads of one process; two containers over one cache directory). `sweep_stale_temporaries`
/// in crates/antt's `sweep` module parses this shape: change the two together. A write that
/// fails removes the file.
pub(crate) fn write_temporary_beside(
    path: &std::path::Path,
    bytes: &[u8],
    first: u128,
) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    let mut number = first;
    let mut tried = 0;
    loop {
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(format!(".tmp.{}.{number:x}", std::process::id()));
        let tmp = std::path::PathBuf::from(tmp);
        tried += 1;
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp);
        match made {
            Ok(mut file) => {
                let written = file.write_all(bytes);
                drop(file);
                return match written {
                    Ok(()) => Ok(tmp),
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e),
            Err(_) if tried < TEMPORARY_NAMES_TRIED => number = number.wrapping_add(1),
            Err(_) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    format!(
                        "{tried} temporary file names in a row beside {} are taken, the last of them {}: delete the files named *.oantt.tmp.* in {}",
                        path.display(),
                        tmp.display(),
                        path.parent().unwrap_or(path).display()
                    ),
                ));
            }
        }
    }
}

/// A file that this process has locked. The lock goes when this is dropped. Closing the file alone would not do: a child that another
/// thread is starting holds a copy of every open file until it runs its program, and the lock would last as long.
pub(crate) struct Locked(std::fs::File);

impl Locked {
    pub(crate) fn alone(file: std::fs::File) -> Result<Locked, std::fs::TryLockError> {
        file.try_lock().map(|()| Locked(file))
    }

    pub(crate) fn shared(file: std::fs::File) -> Result<Locked, std::fs::TryLockError> {
        file.try_lock_shared().map(|()| Locked(file))
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // (if this fails, the lock goes with the last copy)
        let _ = self.0.unlock();
    }
}

#[test]
fn a_lock_goes_though_a_copy_of_its_file_is_open() {
    let path = std::env::temp_dir().join(format!("antt-locked-{}", std::process::id()));
    let open = || std::fs::File::create(&path).expect("made");
    for take in [Locked::alone, Locked::shared] {
        let file = open();
        let copy = file.try_clone().expect("copied");
        let held = take(file).expect("free");
        assert!(Locked::alone(open()).is_err());
        drop(held);
        assert!(Locked::alone(open()).is_ok());
        drop(copy);
    }
    std::fs::remove_file(&path).expect("removed");
}
