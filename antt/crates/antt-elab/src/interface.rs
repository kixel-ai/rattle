// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! AN INTERFACE: the parts ([`crate::carried`]) of all that a module and those below it show, in one file. `src/a/b.iantt` of a library `L` stands for the module `L.a.b`, if that has no file;
//! and a project file mounts the interface of a library as it mounts a folder.
//!
//! It is a lower step's output, kept as an [`Archive`]. What it stands for is not at hand, and comes as parts. The part of a module that has a file is not looked at.
//!
//! A HOST that runs the steps itself can hand on interfaces of the modules that its plug-ins make. Every step that hands something on sets [`crate::session::Own::interface`] and [`Taken::Unlinked`], lists the
//! outputs of lower steps in `cache_below`, and keeps its [`record`] apart from its output. A check that hands nothing on gets all the records ([`Taken::LinkedBy`]), and only its verdict counts. An output that is a folder is not taken by an entry, nor by [`crate::session::check_with`].
//! Such a linked check refuses an accepted axiom that is not built in if anything that its library can reach is not at hand.

use crate::plugin::Plugins;
use crate::project::{Project, Source};
use crate::session::{Archive, Below, FileBelow, Lent};
use antt_formats::archive::{AGAIN, places, summed};
pub use antt_formats::archive::{has_header, listed};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::os::unix::fs::FileExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// An interface as an [`Archive`]. Its sum is believed: each part has checksums of its own, to which it is held as it is read.
#[derive(Debug)]
pub struct Interface {
    /// the module that it stands for
    pub(crate) root: String,
    lies: Lies,
    /// by module: where its part lies
    parts: BTreeMap<String, std::ops::Range<usize>>,
    /// the file's last bytes: [`sum`] of the others
    sum: [u8; 32],
}

#[derive(Debug)]
enum Lies {
    InMemory(Lent),
    /// a part is read when it is asked for; with the file's length and time when it was last seen to be whole
    In(std::fs::File, Mutex<(u64, std::time::SystemTime)>),
}

fn length_and_time(file: &std::fs::File) -> std::io::Result<(u64, std::time::SystemTime)> {
    let it = file.metadata()?;
    Ok((it.len(), it.modified()?))
}

/// The file for `parts` ([`crate::session::HandedBack::parts`]).
pub fn written(root: &str, parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    antt_formats::archive::written(&crate::artifact::kernel_id(), root, parts)
}

impl Interface {
    /// For a host that has the file in memory, or mapped; it must not change while a check runs. Nothing of it is copied, and a check reads of it what it needs. (A part of another build of antt is refused when it is asked for.)
    pub fn lent(all: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Result<Interface, String> {
        let length = (*all).as_ref().len();
        Ok(Interface::of(Lent::new(all, 0..length).expect("it has them"))?.0)
    }

    /// With the build that wrote it.
    fn of(all: Lent) -> Result<(Interface, String), String> {
        let (by, root, parts, sum) = places(std::io::Cursor::new(&*all), all.len(), true)?;
        let lies = Lies::InMemory(all);
        let it = Interface {
            root,
            lies,
            parts,
            sum,
        };
        Ok((it, by))
    }

    /// `whole`: it is read now, and held to its sum.
    pub(crate) fn read(file: &Path, whole: bool) -> Result<Interface, String> {
        // (a pipe would never end)
        if file.metadata().is_ok_and(|it| !it.is_file()) {
            return Err("it is no file".into());
        }
        let (it, by) = match whole {
            true => {
                let all = Lent::from(std::fs::read(file).map_err(|e| e.to_string())?);
                let it = Interface::of(all.clone())?;
                summed(&all).map(|()| it)?
            }
            false => {
                let open = std::fs::File::open(file).map_err(|e| e.to_string())?;
                let then = length_and_time(&open).map_err(|e| e.to_string())?;
                let (by, root, parts, sum) = places(&open, then.0 as usize, true)?;
                let lies = Lies::In(open, then.into());
                let it = Interface {
                    root,
                    lies,
                    parts,
                    sum,
                };
                (it, by)
            }
        };
        match by == crate::artifact::kernel_id() {
            true => Ok(it),
            false => Err(format!("another build of antt wrote it: {AGAIN}")),
        }
    }

    /// Fills `to` from the byte `at` on. `Err` if the file has been written over since it was opened.
    fn read_at(&self, to: &mut [u8], at: usize) -> std::io::Result<()> {
        let (file, then) = match &self.lies {
            Lies::InMemory(all) => return (&all[at..]).read_exact(to),
            Lies::In(file, then) => (file, then),
        };
        let anew = || Err(std::io::Error::other("the interface was written anew"));
        loop {
            let (mut sum, was) = ([0; 32], *then.lock().expect("no panic"));
            file.read_exact_at(to, at as u64)?;
            file.read_exact_at(&mut sum, was.0 - 32)?;
            let now = length_and_time(file)?;
            if sum != self.sum || now == was {
                return if sum == self.sum { Ok(()) } else { anew() };
            }
            // (it may have the same bytes at another time)
            let mut then = then.lock().expect("no panic");
            if *then != now {
                let mut all = vec![0; was.0 as usize];
                file.read_exact_at(&mut all, 0)?;
                let same = all.ends_with(&self.sum) && summed(&all).is_ok();
                if !same || (now.0, length_and_time(file)?) != (was.0, now) {
                    return anew();
                }
                *then = now;
            }
        }
    }

    /// The libraries of whose modules it holds parts.
    pub fn libraries(&self) -> BTreeSet<&str> {
        (self.parts.keys().map(|it| antt_text::show::first_name(it))).collect()
    }
}

impl Archive for Interface {
    fn open(&self, file: FileBelow<'_>) -> std::io::Result<(u64, Box<dyn std::io::Read + '_>)> {
        match file {
            FileBelow::Part(module) => {
                let at = self.parts.get(module).ok_or(std::io::ErrorKind::NotFound)?;
                Ok((at.len() as u64, Box::new(Stretch(self, at.clone()))))
            }
            FileBelow::Sum => Ok((32, Box::new(&self.sum[..]))),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        }
    }
    fn open_from(
        &self,
        file: FileBelow<'_>,
        from: u64,
    ) -> std::io::Result<Box<dyn std::io::Read + '_>> {
        let at = match file {
            FileBelow::Part(module) => self.parts.get(module),
            _ => None,
        };
        let at = at.ok_or(std::io::ErrorKind::NotFound)?;
        let from = (at.start.saturating_add(from as usize)).min(at.end);
        Ok(Box::new(Stretch(self, from..at.end)))
    }
    fn begins_anywhere(&self) -> bool {
        true
    }
    fn lend(&self, module: &str) -> Option<Lent> {
        let at = self.parts.get(module)?;
        if let Lies::InMemory(all) = &self.lies {
            return Some(all.stretch(at.clone()));
        }
        // (a larger one is read as it is needed)
        (at.len() < 1 << 16).then_some(())?;
        let mut bytes = vec![0; at.len()];
        self.read_at(&mut bytes, at.start).ok()?;
        Some(bytes.into())
    }
    fn parts(&self) -> Vec<String> {
        self.parts.keys().cloned().collect()
    }
    fn has_rests(&self) -> bool {
        false
    }
}

/// Some of its bytes, read by their places: several threads share the file.
struct Stretch<'i>(&'i Interface, std::ops::Range<usize>);

impl std::io::Read for Stretch<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let most = to.len().min(self.1.len());
        self.0.read_at(&mut to[..most], self.1.start)?;
        self.1.start += most;
        Ok(most)
    }
}

/// The files `X.iantt` in and below `src`, the source root of `library`; each with the module that its place names.
fn standing_in(src: &Path, library: &str) -> Vec<(String, PathBuf)> {
    let (mut folders, mut found) = (vec![(library.to_string(), src.to_path_buf())], Vec::new());
    while let Some((module, folder)) = folders.pop() {
        for it in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = it.file_name();
            let Some(name) = name.to_str() else { continue };
            let child = name.strip_suffix(".iantt");
            let plain = child.unwrap_or(name);
            if plain.contains('.') || crate::project::check_module_name(plain).is_err() {
                continue;
            }
            let below = (format!("{module}.{plain}"), it.path());
            match child {
                Some(_) => found.push(below),
                None if it.file_type().is_ok_and(|it| it.is_dir()) => folders.push(below),
                None => {}
            }
        }
    }
    found
}

/// The interfaces that `project` mounts, and those that stand in its libraries' trees if `how` looks for them, with the modules that are then not at hand. `None`: it has none.
/// `writes`: the roots of which the check writes an interface. `is_named`: whether the `mod` lines that can be read lead to a module.
pub(crate) fn of(
    (project, looked): (&Project, &crate::project::Looked),
    (how, writes): (&Taken, &[&String]),
    is_named: &mut dyn FnMut(&str) -> bool,
) -> Result<Option<Plugins>, String> {
    let has_a_file = |name: &str| looked.a_file_of(name, project) == Some(true);
    let (mut files, mut absent) = (BTreeMap::new(), BTreeSet::new());
    for library in &project.libraries {
        if let Source::Interface { file } = &library.source {
            files.insert(file.clone(), None);
            absent.insert(library.name.clone());
        }
        let src = library
            .src()
            .filter(|_| !matches!(how, Taken::No | Taken::Mounted));
        for (module, file) in src.map_or(Vec::new(), |src| standing_in(src, &library.name)) {
            // (Once a folder's interface replaces its texts, the checks above read this file. The file of another module may be mounted.)
            let below =
                |root: &&String| root.contains('.') && module.starts_with(&format!("{root}."));
            let its_own = || Interface::read(&file, false).map_or(true, |it| it.root == module);
            if !has_a_file(&module) && is_named(&module) {
                files.insert(file, Some(module));
            } else if writes.iter().any(below) && its_own() {
                let file = file.display();
                return Err(format!(
                    "{file} is left over: its module has a text, or no `mod` line leads to it. Delete it"
                ));
            }
        }
    }
    if files.is_empty() {
        return Ok(None);
    }
    let mut below = Vec::new();
    for (file, module) in files {
        let bad = |why| format!("{}: {why}", file.display());
        // (an editor outlives the file, and a link goes by the sums)
        let whole = matches!(how, Taken::Mounted) || how.is_linked();
        let it = Interface::read(&file, whole).map_err(bad)?;
        if module.is_some_and(|module| module != it.root) {
            let root = crate::project::written_out(&it.root);
            return Err(bad(format!(
                "it is the interface of {root}: put it where that module's file would be"
            )));
        }
        // (of each part in a library of files, the highest module on the way down to it that has no file)
        for name in it.parts.keys() {
            let first = antt_text::show::first_name(name);
            let Some(library) = project.library(first) else {
                let first = crate::project::written_out(first);
                return Err(bad(format!(
                    "it shows something of library `{first}`: mount that library or its interface"
                )));
            };
            if project.libraries[library].src().is_some() {
                let above = name.match_indices('.').map(|(dot, _)| &name[..dot]);
                let mut down = above.chain([&**name]).skip(1);
                absent.extend(down.find(|it| !has_a_file(it)).map(str::to_string));
            }
        }
        below.push(Below {
            dir: file,
            modules: Default::default(),
            under: Vec::new(),
            archive: Some(Arc::new(it)),
        });
    }
    Ok(Some(Plugins::none_over(below, absent)))
}

/// On what terms a check takes interfaces. What it proves over them holds of every state of the sources that has them all, and there may be no such state.
#[derive(Clone, Debug, Default)]
pub enum Taken {
    /// none is looked for, and a project that mounts one is refused
    #[default]
    No,
    /// for an editor: none is looked for, and what is mounted is taken as it is
    Mounted,
    /// As they are. The outputs of steps that a host lists are taken so only by a check that writes an interface.
    Unlinked,
    /// if the records in this folder ([`record`]) show them to be of one build
    Linked(PathBuf),
    /// if these records do
    LinkedBy(Vec<Vec<u8>>),
}

impl Taken {
    pub(crate) fn is_linked(&self) -> bool {
        matches!(self, Taken::Linked(_) | Taken::LinkedBy(_))
    }
}

/// What a session that reads or writes interfaces tells of them.
#[derive(Debug, Default)]
pub struct Met {
    /// those that it read, each with its [`sum`]
    pub files: Vec<(PathBuf, String)>,
    /// [`Taken::Linked`], [`Taken::LinkedBy`]
    pub linked: bool,
    /// of a session that wrote one and refused nothing: the modules under its root that it checked itself, and the named blocks in them at whose bodies a hash has ended
    pub(crate) checked: std::sync::OnceLock<BTreeSet<String>>,
    /// and the `mod` lines that it read in those modules, and those on which its parts rest
    pub(crate) lines: std::sync::OnceLock<Lines>,
    /// and the source texts that it read, and whether those are all: of a plug-in's libraries only some are listed
    pub(crate) texts: std::sync::OnceLock<(Texts, bool)>,
    /// Files present even if the step did not open them. A missing module can
    /// change resolution just as a change to a successfully read one can.
    pub(crate) sources: Sources,
    /// The libraries that the axioms of a linked session over a host's steps can reach.
    /// In these it takes no checked file of a lower step that was made over parts or reaches a part here, because nothing holds such a file to what its names meant.
    pub(crate) by_texts: Vec<Reached>,
}

/// By module: one hash of its text, the libraries at which its paths may begin and, for a library's root, the mounts in its tree.
pub(crate) type Texts = BTreeMap<String, String>;

/// By library, all its source files and the modules that interfaces replaced.
pub(crate) type Sources = BTreeMap<String, (Texts, BTreeSet<String>)>;

/// Libraries, by name. `None`: any.
pub(crate) type Reached = Option<BTreeSet<String>>;

pub(crate) fn is_reached(module: &str, all: &Reached) -> bool {
    (all.as_ref()).is_none_or(|all| all.contains(antt_text::show::first_name(module)))
}

/// An axiom is accepted by its name, so its statement must be the one that the texts give.
pub(crate) struct Witness<'w> {
    /// accepted axioms whose statements may rest on a part, each with the libraries that the texts of its library can reach
    pub axioms: Vec<(String, Reached)>,
    /// the entry of [`Texts`] for a module at hand. `None`: it is not at hand.
    pub sources: &'w Sources,
    pub here: &'w mut dyn FnMut(&str) -> Option<String>,
}

/// `mod` lines, by the child's whole name: whether it is `pub`, and the library that is mounted there.
pub(crate) type Lines = BTreeMap<String, (bool, Option<String>)>;

/// Host sums need not be SHA-256. Every byte identifies the output.
fn hex(sum: &[u8]) -> String {
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn library_sum(files: &Texts) -> String {
    // Texts is ordered by module name. Hash the names as well as the texts,
    // so adding a previously missing file changes this sum.
    crate::artifact::sha256(&serde_json::to_vec(files).expect("source hashes"))
}

/// What the step that wrote `file` read and checked. It moves when they do, so it is an input of the link alone. `file`: what [`written`] gave, or the [`FileBelow::Sum`] of a step whose output is
/// no such file. `root` must be unique. The record of a step that refused something links with nothing.
pub fn record(root: &str, file: &[u8], met: &Met) -> Vec<u8> {
    let read = BTreeSet::from_iter(met.files.iter().map(|it| &it.1));
    // Only an intact native interface has a trailing checksum. Never slice
    // an opaque FileBelow::Sum just because it is longer than 32 bytes.
    let native = places(std::io::Cursor::new(file), file.len(), false)
        .ok()
        .filter(|(_, name, _, _)| name == root && summed(file).is_ok());
    let host = native.is_none();
    let wrote = native.map_or_else(|| hex(file), |(_, _, _, sum)| hex(&sum));
    let (checked, lines) = (met.checked.get(), met.lines.get());
    let mut it = serde_json::json!({"root": root, "wrote": wrote, "read": read, "checked": checked, "lines": lines});
    if let Some((texts, all)) = met.texts.get() {
        it["texts"] = serde_json::json!(texts);
        it["all-texts"] = (*all).into();
    }
    // A file interface may later hide just a subtree of a mounted library.
    // Keep its inventory for comparing the remaining siblings. A host that
    // hands on a whole tree can use one digest per complete library.
    let mut complete = BTreeMap::new();
    let mut listed = BTreeMap::new();
    for (name, source) in &met.sources {
        if host && source.1.is_empty() {
            complete.insert(name, library_sum(&source.0));
        } else {
            listed.insert(name, source);
        }
    }
    it["sources"] = serde_json::json!(listed);
    it["libraries"] = serde_json::json!(complete);
    it["seal"] = crate::artifact::sha256(it.to_string().as_bytes()).into();
    it.to_string().into_bytes()
}

/// Publish an interface and its record. Publishers with different caches
/// coordinate on a stable sibling inode. A killed publisher leaves no lock.
/// Between renames a link sees a matching checksum or refuses the pair.
pub fn publish(to: &Path, bytes: &[u8], record: &[u8]) -> std::io::Result<()> {
    publish_checked(to, bytes, record, || Ok(()))
}

/// Like [`publish`], staging both files under the lock and running `check` before replacing either.
pub fn publish_checked(
    to: &Path,
    bytes: &[u8],
    record: &[u8],
    check: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    let beside = |suffix: &str| {
        let mut name = to.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let guard = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(beside(".lock"))?;
    let _guard = crate::atomic_write::Locked::alone(guard)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let record_at = beside(".record");
    let staged_record = crate::atomic_write::write_temporary_beside(&record_at, record, now)?;
    let staged_iface = match crate::atomic_write::write_temporary_beside(to, bytes, now) {
        Ok(tmp) => tmp,
        Err(e) => {
            let _ = std::fs::remove_file(&staged_record);
            return Err(e);
        }
    };
    let outcome = check()
        .and_then(|()| std::fs::rename(&staged_record, &record_at))
        .and_then(|()| std::fs::rename(&staged_iface, to));
    if outcome.is_err() {
        let _ = std::fs::remove_file(&staged_record);
        let _ = std::fs::remove_file(&staged_iface);
    }
    outcome
}

pub(crate) fn sums<'b>(
    below: impl Iterator<Item = &'b Below>,
) -> Result<Vec<(PathBuf, String)>, String> {
    let sum = |it: &Below| match it.bytes(FileBelow::Sum) {
        Ok(sum) if sum.len() >= 32 => Ok((it.dir.clone(), hex(&sum))),
        _ => Err(format!(
            "{} states no sum of 32 bytes or more, by which a step's record could name it: run that step again, or have its archive give one",
            it.dir.display()
        )),
    };
    below.map(sum).collect()
}

/// Whether the file `at` ends in that sum.
pub(crate) fn still_has(at: &Path, sum: &str) -> bool {
    let last = |file: std::fs::File| {
        let bytes = sum.len() / 2;
        let length = file.metadata()?.len();
        let mut it = vec![0; bytes];
        file.read_exact_at(&mut it, length.saturating_sub(bytes as u64))
            .map(|()| it)
    };
    sum.len() >= 64
        && at.is_file()
        && (std::fs::File::open(at).and_then(last)).is_ok_and(|it| hex(&it) == sum)
}

impl Met {
    /// Whether all that was read in `below` is of the outputs that [`taken`] was asked about. A folder is read by and by, and its step may run meanwhile.
    pub(crate) fn have_stayed(&self, below: &crate::session::Lower) -> bool {
        below.folders_have_stayed(false)
            && sums(below.steps().map(|it| it.0)).is_ok_and(|now| now == self.files)
    }
}

/// The interfaces `below`, if they may be taken. `differs`: whether what is at hand has another line for a child that comes as a part, or of a step whose file is read (the flag); `None`: it does not say.
pub(crate) fn taken<'b>(
    how: &Taken,
    below: impl Iterator<Item = &'b Below>,
    differs: (Differs<'_>, Witness<'_>),
) -> Result<Met, String> {
    let files = sums(below)?;
    match (how, files.first()) {
        (Taken::No, Some((file, _))) => {
            return Err(format!(
                "{} is an interface: give `--interfaces` to take it on trust, or `--recheck-links` with the folder of all steps' records",
                file.display()
            ));
        }
        (Taken::Linked(folder), _) => {
            let bad = |at: &Path, why: std::io::Error| format!("{}: {why}", at.display());
            let read = |it: std::io::Result<std::fs::DirEntry>| {
                let at = it.map_err(|e| bad(folder, e))?.path();
                let bytes = std::fs::read(&at).map_err(|e| bad(&at, e))?;
                Ok((at.display().to_string(), bytes))
            };
            let all = std::fs::read_dir(folder).map_err(|e| bad(folder, e))?;
            let among = format!("in {}", folder.display());
            linked((&among, &mut all.map(read)), &files, differs)?
        }
        (Taken::LinkedBy(all), _) => {
            let named = |(n, it): (usize, &Vec<u8>)| Ok((format!("record {n}"), it.clone()));
            let all = &mut all.iter().enumerate().map(named);
            linked(("that were given", all), &files, differs)?
        }
        _ => {}
    }
    let linked = how.is_linked();
    Ok(Met {
        files,
        linked,
        ..Met::default()
    })
}

type Record = (String, Vec<u8>);
type Differs<'d> = &'d mut dyn FnMut(&str, &(bool, Option<String>), bool) -> Option<bool>;

/// THE LINK. One step wrote for each root, and one checked each module or named block; each interface that was read was written by one of them; no step lies below itself; and those on which the check rests have read one tree of modules. Then every body that a file
/// leaves out under a hash of its type alone is one step's, and putting the bodies in, from the lowest step up, gives one state of which all that was proved holds.
/// And under an axiom ([`Witness`]) that state is of one set of texts: those at hand, or else those that the steps which check them have read.
/// `among`: where the records are, in words; then each with its name.
fn linked(
    (among, records): (&str, &mut dyn Iterator<Item = Result<Record, String>>),
    read: &[(PathBuf, String)],
    (differs, witness): (Differs<'_>, Witness<'_>),
) -> Result<(), String> {
    type Names = BTreeSet<String>;
    let mixed = |why: String| Err(format!("the records {among} do not show one build: {why}"));
    let (mut steps, mut by) = (
        BTreeMap::<String, Names>::new(),
        BTreeMap::<_, Names>::new(),
    );
    let (mut modules, mut trees, mut texts) = (BTreeMap::new(), Vec::new(), BTreeMap::new());
    let mut sources = BTreeMap::new();
    let mut complete = BTreeMap::new();
    // Only these can confirm the text of an axiom.
    let mut lists_all = Names::new();
    for it in records {
        let (at, bytes) = it?;
        let mut it: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let seal = it.as_object_mut().and_then(|it| it.remove("seal"));
        if seal.as_ref().and_then(|it| it.as_str())
            != Some(&crate::artifact::sha256(it.to_string().as_bytes()))
        {
            return mixed(format!(
                "{at} has a missing or invalid checksum. Run that step again"
            ));
        }
        let fields = ["root", "wrote", "read", "checked", "lines"].map(|key| it[key].clone());
        let (root, wrote, its, checked, lines): (String, String, Names, Names, Lines) =
            serde_json::from_value(fields.into())
                .map_err(|_| format!("{at}: it is no record of a step that was accepted"))?;
        if steps.insert(root.clone(), its).is_some() {
            return mixed(format!("there are two records for {root}"));
        }
        if let Some(module) = checked.iter().find(|it| modules.contains_key(*it)) {
            return mixed(format!("two steps checked {module}"));
        }
        let seen = serde_json::from_value::<Sources>(it["sources"].take())
            .map_err(|_| format!("{at}: missing source inventory, run that step again"))?;
        sources.insert(root.clone(), seen);
        let sums = serde_json::from_value::<Texts>(it["libraries"].take())
            .map_err(|_| format!("{at}: missing library hashes, run that step again"))?;
        complete.insert(root.clone(), sums);
        if it["all-texts"] == true {
            lists_all.insert(root.clone());
        }
        let listed = serde_json::from_value::<Texts>(it["texts"].take());
        texts.insert(root.clone(), listed.ok());
        modules.extend(checked.into_iter().map(|it| (it, trees.len())));
        trees.push((root.clone(), lines));
        by.entry(wrote).or_default().insert(root);
    }
    if let Some((file, _)) = read.iter().find(|it| !by.contains_key(&it.1)) {
        return mixed(format!("no step wrote {}", file.display()));
    }
    let unwritten = |its: &Names| its.iter().any(|it| !by.contains_key(it));
    if let Some((root, _)) = steps.iter().find(|it| unwritten(it.1)) {
        return mixed(format!("{root} read an interface that no step wrote"));
    }
    // (Only the steps below this check count. Its own texts and mounts decide first. Else the step that checked a module states all its lines.)
    let with_those_below = |mut todo: Vec<_>| {
        let mut all = BTreeSet::new();
        while let Some(root) = todo.pop() {
            if all.insert(root) {
                todo.extend(steps[root].iter().flat_map(|sum| &by[sum]));
            }
        }
        all
    };
    let below = with_those_below(read.iter().flat_map(|it| &by[&it.1]).collect());
    let no = |axiom, why| mixed(format!("the axiom {axiom} is allowed by name, but {why}"));
    let mut beneath = BTreeMap::new();
    for (axiom, reached) in &witness.axioms {
        let had = |its: &Texts| its.keys().any(|it| is_reached(it, reached));
        let had = (below.iter().copied())
            .filter(|root| !lists_all.contains(*root) || texts[*root].as_ref().is_none_or(had));
        for root in with_those_below(had.collect()) {
            let Some(its) = texts[root].as_ref().filter(|_| lists_all.contains(root)) else {
                let why = format!(
                    "the record of {root} does not list all the texts that it read. Run that step again with `antt interface`"
                );
                return no(axiom, why);
            };
            beneath.extend(its.keys().map(|module| (module, axiom)));
        }
    }
    let mut now = |module: &String| match (witness.here)(module) {
        Some(here) => Some((None, here)),
        None => {
            let owner = &trees[*modules.get(module)?].0;
            Some((Some(&**owner), texts[owner].as_ref()?.get(module)?.clone()))
        }
    };
    let beneath = BTreeMap::from_iter(beneath.into_iter().map(|it| (it.0, (it.1, now(it.0)))));
    for (root, its) in &texts {
        for (module, hash) in its.iter().flatten() {
            let why = match beneath.get(module) {
                // (any step's record can show that the owner's record is old)
                Some((_, Some((by, now))))
                    if now != hash && (by.is_some() || below.contains(root)) =>
                {
                    format!(
                        "{root} and {} did not read the same text or mounts for {module}. Run the older step again, and each step that read its file, or delete their files and records",
                        by.unwrap_or("this check")
                    )
                }
                Some((_, None)) => format!(
                    "{root} read a text of {module} that nothing here can confirm. Mount the folder of that module, or add the record of the step that checks it"
                ),
                _ => continue,
            };
            return no(beneath[module].0, why);
        }
    }
    // A live input always takes precedence, even if no axiom was named
    // explicitly. This also covers a host's modules outside a project.
    let mut live = BTreeMap::new();
    for &root in &below {
        for (library, sum) in &complete[root] {
            let Some((now, hidden)) = witness.sources.get(library) else {
                continue;
            };
            if !hidden.is_empty() || live.entry(library).or_insert_with(|| library_sum(now)) != sum
            {
                return mixed(format!(
                    "{root} and this check do not have the same complete sources for {library}. Run that step again with the current mounts"
                ));
            }
        }
        for (module, hash) in texts[root].iter().flatten() {
            if !beneath.contains_key(module)
                && (witness.here)(module).is_some_and(|now| &now != hash)
            {
                return mixed(format!(
                    "{root} and this check did not read the same text or mounts for {module}. Run that step again"
                ));
            }
        }
        // Compare in both directions, except under a subtree deliberately
        // handed over as an interface on either side of the link.
        for (library, (was, absent)) in &sources[root] {
            let Some((now, missing)) = witness.sources.get(library) else {
                continue;
            };
            for name in was.keys().chain(now.keys()) {
                let hidden = |at: &String| {
                    name == at || name.strip_prefix(at).is_some_and(|it| it.starts_with('.'))
                };
                if was.get(name) != now.get(name) && !absent.iter().chain(missing).any(hidden) {
                    return mixed(format!(
                        "{root} and this check did not read the same text or mounts for {name}. Run that step again"
                    ));
                }
            }
        }
    }
    modules.retain(|_, at| below.contains(&trees[*at].0));
    let mut met = BTreeMap::new();
    for (at, (root, lines)) in trees.iter().enumerate() {
        let is_read = read.iter().any(|it| by[&it.1].contains(root));
        for (child, line) in lines.iter().filter(|_| below.contains(root)) {
            let owner = child.rsplit_once('.').and_then(|it| modules.get(it.0));
            let (other, its) = &trees[*owner.unwrap_or(met.entry(child).or_insert(at))];
            let other = match differs(child, line, is_read) {
                Some(true) => "this check",
                None if its.get(child) != Some(line) => other,
                _ => continue,
            };
            return mixed(format!(
                "{root} and {other} did not read the same mount or `mod` line for {child}. Run the older step and those that read its file again, or delete their files and records"
            ));
        }
    }
    while let Some(first) = steps.keys().next().cloned() {
        // (where several steps wrote the same, one of them is enough)
        let to_come = |sum: &String| by[sum].iter().all(|root| steps.contains_key(root));
        let waits = |its: &Names| its.iter().any(to_come);
        let lowest = steps
            .iter()
            .filter(|it| !waits(it.1))
            .map(|it| it.0.clone());
        let lowest = Names::from_iter(lowest);
        if lowest.is_empty() {
            return mixed(format!(
                "{first} lies below itself, or over a step that does"
            ));
        }
        steps.retain(|root, _| !lowest.contains(root));
    }
    Ok(())
}
