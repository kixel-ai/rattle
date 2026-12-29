// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! The checked files (`.oantt`) of a folder or an archive: what each says of itself, and their check by a session.

use crate::built_in::{FORMAT, LINE_KEYS};
use crate::direct::Whole;
use crate::{Failed, counted, is_under_prim, refused};
use antt_terms::Globals;
use antt_text::binary::{Bodyless, names_in};
use antt_text::checksum::Xxh64;
use antt_text::hash::Sha256;
use antt_text::names::text_name;
use antt_text::session::Body;
use antt_text::{FrontErrorKind, Pool, Session};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread::ScopedJoinHandle;

type Views = [String; 2];

fn views(text: &str, optional: bool) -> Option<Views> {
    let (public, all) = text.split_once(' ')?;
    for word in [public, all] {
        if optional && word == "-" {
            continue;
        }
        let hex = word.strip_prefix("sha256:")?;
        if hex.len() != 64 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
    }
    Some([public.into(), all.into()])
}

/// What a checked file says of itself.
struct Head {
    module: String,
    library: String,
    source: String,
    exports: Views,
    seen: Vec<(String, Views)>,
    imports: Vec<String>,
    saw: Vec<String>,
    natives: String,
    is_a_part: bool,
    is_unfinished: bool,
    count: usize,
    items: Arc<[u8]>,
}

/// A second reader of the format of `antt-elab/src/artifact.rs`. `None`: the file is damaged, has a kind of line that is not among [`LINE_KEYS`], or repeats a line that may stand once.
fn head(bytes: &[u8], verify: bool) -> Option<Head> {
    let mut seal = Sha256::new();
    let mut seen = Vec::new();
    let (mut at, mut sum) = (0, Xxh64::new());
    let (mut imports, mut saw, mut lines) = (Vec::new(), Vec::new(), BTreeMap::new());
    while !lines.contains_key("body") {
        let end = at + bytes[at..].iter().position(|&b| b == b'\n')?;
        let line = std::str::from_utf8(bytes[at..end].strip_prefix(b"--@ ")?).ok()?;
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if verify && !matches!(key, "seal" | "head" | "digest" | "body") {
            seal.bytes(&bytes[at..=end]);
        }
        if key != "digest" {
            sum.update(&bytes[at..=end]);
        }
        at = end + 1;
        match key {
            "import" | "saw" => {
                let (module, hashes) = value.split_once(' ')?;
                if verify {
                    seen.push((module.into(), views(hashes, true)?));
                }
                if key == "import" {
                    &mut imports
                } else {
                    &mut saw
                }
                .push(module.into());
            }
            "stands" | "written" | "passes" | "applies" | "covers" | "asked" | "limits" => {}
            _ if LINE_KEYS.split(' ').any(|it| it == key) && lines.insert(key, value).is_none() => {
            }
            _ => return None,
        }
    }
    let number = |key| lines.get(key)?.parse::<usize>().ok();
    let reads = match lines.get("reads")?.split(' ').collect::<Vec<_>>()[..] {
        ["complete", _, bytes] => bytes.parse().ok()?,
        ["incomplete"] => 0,
        _ => return None,
    };
    // (the body: items, directory, what the module shows, reads; the digest leaves the third out)
    let body = Some(&bytes[at..]).filter(|it| Some(it.len()) == number("body"))?;
    let (rest, reads) = body.split_at(body.len().checked_sub(reads)?);
    let (rest, shows) = rest.split_at(rest.len().checked_sub(number("shows")?)?);
    sum.update(rest);
    sum.update(reads);
    (*lines.get("digest")? == format!("xxh64:{:016x}", sum.finish())).then_some(())?;
    let is_a_part = lines.contains_key("part");
    let mut exports = Views::default();
    if verify {
        // The writer length-prefixes each original header line and the whole body.
        // The seal itself, framing lengths and fast checksums are added afterwards.
        seal.bytes(body);
        if *lines.get("seal")? != seal.finish().to_hex() || is_a_part {
            return None;
        }
        exports = views(lines.get("exports")?, false)?;
        let mut content = Sha256::new();
        content.bytes(b"antt-content-2");
        content.str(&exports[1]);
        content.bytes(shows);
        if *lines.get("content")? != format!("sha256:{}", content.finish().to_hex()) {
            return None;
        }
    }
    let directory = if is_a_part { 0 } else { number("directory")? };
    let items = &rest[..rest.len().checked_sub(directory)?];
    Some(Head {
        module: lines.get("module")?.to_string(),
        library: lines.get("library").copied().unwrap_or_default().into(),
        source: lines.get("source").copied().unwrap_or_default().into(),
        exports,
        seen,
        imports,
        saw,
        natives: lines.get("natives").copied().unwrap_or_default().into(),
        is_a_part,
        is_unfinished: *lines.get("holes")? != "[]"
            || ["skipped", "refused"].map(|it| lines.contains_key(it)) != [false; 2],
        count: number("items")?,
        items: items.into(),
    })
}

/// Over all inputs: the modules that have a whole file, with its items, the modules that should have one and why, and what else the files say is missing.
#[derive(Default)]
pub struct Missing {
    whole: BTreeMap<String, Arc<[u8]>>,
    exports: BTreeMap<String, Views>,
    seen: Vec<(String, String, Views)>,
    wanted: BTreeMap<String, String>,
    said: Vec<String>,
}

impl Missing {
    /// Compare both recorded views, including edges across input boundaries.
    /// A dash means the writer did not inspect that view. Missing files are
    /// independently refused by `told`, except for the built-in texts.
    pub fn verify(&self) -> Result<(), Failed> {
        for (file, module, expected) in &self.seen {
            if let Some(actual) = self.exports.get(module)
                && expected.iter().zip(actual).any(|(e, a)| e != "-" && e != a)
            {
                return Err((
                    1,
                    format!("{file}: import or saw hash differs for {module}"),
                ));
            }
        }
        Ok(())
    }

    pub fn told(self) -> Vec<String> {
        let no_file = (self.wanted.iter())
            .filter(|(m, _)| !is_under_prim(m) && !self.whole.contains_key(*m))
            .map(|(m, why)| format!("the module {} has no whole file: {why}", text_name(m)));
        no_file.chain(self.said).collect()
    }
}

enum Found {
    SourceOnly,
    OfAnotherFormat,
    Damaged,
    Checked(Box<Head>),
}

impl Found {
    fn of(bytes: &[u8], verify: bool) -> Found {
        if bytes.is_empty() || bytes.starts_with(b"--@ antt-source-only ") {
            Found::SourceOnly
        } else if !bytes.starts_with(format!("--@ antt-checked {FORMAT}\n").as_bytes()) {
            Found::OfAnotherFormat
        } else {
            head(bytes, verify).map_or(Found::Damaged, |it| Found::Checked(it.into()))
        }
    }
}

pub fn unread(path: &Path, e: std::io::Error) -> Failed {
    let no_room = e.kind() == std::io::ErrorKind::OutOfMemory;
    (if no_room { 3 } else { 2 }, format!("{path:?}: {e}"))
}

pub fn read(path: &Path) -> Result<std::fs::File, Failed> {
    match path.metadata().map_err(|e| unread(path, e))?.is_file() {
        true => std::fs::File::open(path).map_err(|e| unread(path, e)),
        false => Err((2, format!("{path:?} is not a regular file"))),
    }
}

pub fn absolute(path: &Path) -> Result<PathBuf, Failed> {
    std::path::absolute(path).map_err(|e| unread(path, e))
}

/// Hands `take` each checked file of a folder (and of `long/` in it) or of an `ar` archive, with what to call it. The result says what was not read.
fn each_file(
    asked: &crate::Asked,
    at: &Path,
    threads: usize,
    mut take: impl FnMut(Found, String) -> Result<(), Failed>,
) -> Result<String, Failed> {
    let mut bytes = Vec::new();
    let verify = asked.sources.is_some();
    if at.extension().is_some_and(|it| it == "a") {
        let mut archive = std::io::BufReader::new(read(at)?);
        let bad = || (1, format!("{at:?} is not a GNU archive, or is cut short"));
        let (mut header, mut place, mut names) = ([0; 60], 8, Vec::new());
        let mut others = 0;
        archive.read_exact(&mut header[..8]).map_err(|_| bad())?;
        (header[..8] == *b"!<arch>\n")
            .then_some(())
            .ok_or_else(bad)?;
        while archive.read(&mut header[..1]).map_err(|e| unread(at, e))? == 1 {
            archive.read_exact(&mut header[1..]).map_err(|_| bad())?;
            let size = String::from_utf8_lossy(&header[48..58]).trim().parse();
            let size: u64 = size.map_err(|_| bad())?;
            bytes.clear();
            let got = ((&mut archive).take(size.next_multiple_of(2))).read_to_end(&mut bytes);
            got.map_err(|e| unread(at, e))?;
            let member = bytes.get(..size as usize).ok_or_else(bad)?;
            // (a first member `//` holds long names, and `/N` is the name at its byte N)
            let short = header[..16].trim_ascii_end();
            // (under the BSD name `#1/N`, or another end of the header, ar reads other bytes as the file)
            let gnu = !short.starts_with(b"#1/") && header.ends_with(b"`\n");
            gnu.then_some(()).ok_or_else(bad)?;
            let long = (String::from_utf8_lossy(short).strip_prefix('/'))
                .and_then(|it| names.get(it.parse().ok()?..));
            let name = long.unwrap_or(short).iter().take(200);
            let name = Vec::from_iter(name.copied().take_while(|&b| b != b'\n'));
            // (what Rattle's driver keeps beside the checked files)
            let beside = ["rests/", "sum/all.oantt/", "/passes.oantt/"];
            let is_beside = beside.iter().any(|it| name.starts_with(it.as_bytes()));
            let name = format!("{at:?}, the member {:?}", String::from_utf8_lossy(&name));
            match member.starts_with(b"--@ ") {
                false if place == 8 && short == b"//" => names = member.to_vec(),
                false if is_beside => others += 1,
                _ => take(Found::of(member, verify), name)?,
            }
            place += 60 + bytes.len();
        }
        return Ok(counted(others, "other member"));
    }
    if at.is_file() {
        let why = "is no folder, and is not named X.core.antt or X.a";
        return Err((2, format!("{at:?} {why}")));
    }
    let mut todo = vec![at.to_path_buf()];
    let mut others = 0;
    let mut excluded = Vec::new();
    let selected = asked
        .files
        .iter()
        .map(|s| absolute(Path::new(s)))
        .collect::<Result<BTreeSet<_>, _>>()?;
    while let Some(folder) = todo.pop() {
        let paths: Result<BTreeSet<_>, _> = folder
            .read_dir()
            .and_then(|all| all.map(|it| Ok(it?.path())).collect());
        let mut files = Vec::new();
        for path in paths.map_err(|e| unread(&folder, e))? {
            let abs = absolute(&path)?;
            if asked.excluded.contains(&abs) {
                excluded.push(format!(", excluded {path:?}"));
                continue;
            }
            let meta = path.symlink_metadata().map_err(|e| unread(&path, e))?;
            let uninspected = || {
                (
                    2,
                    format!(
                        "{path:?} would be uninspected: select its directory separately or pass --exclude PATH"
                    ),
                )
            };
            if meta.is_dir() {
                if selected.contains(&abs) {
                    continue;
                }
                if path == at.join("long")
                    || path == at.join("records")
                    || path == at.join("records/long")
                {
                    todo.push(path);
                } else {
                    return Err(uninspected());
                }
            } else if !meta.is_file() || path.as_os_str().as_encoded_bytes().ends_with(b".iantt") {
                return Err(uninspected());
            } else if path.as_os_str().as_encoded_bytes().ends_with(b".oantt") {
                if path.starts_with(at.join("records")) {
                    // Record packs are not kernel items. Check their kind, not just the folder.
                    let mut prefix = [0; b"--@ antt-records ".len()];
                    if !path
                        .as_os_str()
                        .as_encoded_bytes()
                        .ends_with(b".decls.oantt")
                        || read(&path)?.read_exact(&mut prefix).is_err()
                        || &prefix != b"--@ antt-records "
                    {
                        return Err(uninspected());
                    }
                    others += 1;
                } else {
                    files.push(path);
                }
            } else {
                others += 1;
            }
        }
        let whole = |path: &PathBuf| {
            let mut bytes = Vec::new();
            (read(path)?.read_to_end(&mut bytes)).map_err(|e| unread(path, e))?;
            Ok(Found::of(&bytes, verify))
        };
        for (path, it) in files.iter().zip(on_threads(threads, &files, whole)) {
            take(it?, format!("{path:?}"))?;
        }
    }
    Ok(counted(others, "other file") + &excluded.concat())
}

/// `work` of each, on so many threads, in the order of `all`.
pub fn on_threads<'a, A: Sync, B: Send>(
    threads: usize,
    all: &'a [A],
    work: impl Fn(&'a A) -> B + Sync,
) -> Vec<B> {
    let next = AtomicUsize::new(0);
    let some = || {
        let taken = std::iter::repeat_with(|| next.fetch_add(1, Relaxed));
        Vec::from_iter(taken.map_while(|k| Some((k, work(all.get(k)?)))))
    };
    let mut done = std::thread::scope(|s| {
        let begin = |_| std::thread::Builder::new().spawn_scoped(s, some).ok();
        let others = Vec::from_iter((1..threads).filter_map(begin));
        let join = |it: ScopedJoinHandle<_>| it.join().unwrap_or_else(|it| resume_unwind(it));
        Vec::from_iter(some().into_iter().chain(others.into_iter().flat_map(join)))
    });
    done.sort_by_key(|it| it.0);
    Vec::from_iter(done.into_iter().map(|it| it.1))
}

/// Each number after those `below` it, with its height. A circle is cut.
pub fn in_order(below: &[Vec<usize>]) -> Vec<(usize, usize)> {
    let (mut height, mut order) = (vec![None; below.len()], Vec::new());
    for root in 0..below.len() {
        let mut work = vec![(root, false)];
        while let Some((k, ready)) = work.pop() {
            if ready {
                let above = |&j: &usize| height[j].map_or(0, |it| it + 1);
                let its = below[k].iter().map(above).max().unwrap_or(0);
                height[k] = Some(its);
                order.push((its, k));
            } else if height[k].is_none() {
                height[k] = Some(0);
                work.push((k, true));
                work.extend(below[k].iter().map(|&j| (j, false)));
            }
        }
    }
    order.sort_by_key(|it| it.0);
    order
}

/// The whole files of a folder or an archive, by the names of their modules, each with what to call it.
pub struct Input<'a> {
    at: &'a str,
    modules: Vec<(Box<Head>, String)>,
    natives: BTreeSet<&'static str>,
    /// what was not checked, or not read
    but: String,
}

pub fn input<'a>(
    asked: &crate::Asked,
    at: &'a str,
    threads: usize,
    missing: &mut Missing,
) -> Result<Input<'a>, Failed> {
    let (mut modules, mut parts, mut copies) = (BTreeMap::new(), 0, 0);
    let (mut natives, mut all) = (BTreeSet::new(), Vec::new());
    let not_read = each_file(asked, Path::new(at), threads, |found, file| {
        let mut head = match found {
            Found::SourceOnly => {
                (missing.said).push(format!(
                    "{file} stands for a module that has no checked file"
                ));
                return Ok(());
            }
            Found::OfAnotherFormat => {
                return Err((
                    1,
                    format!(
                        "{file} is not a checked file of format {FORMAT}: check its project with this build's antt"
                    ),
                ));
            }
            Found::Damaged => {
                let why = format!(
                    "is damaged (digest, seal, content or header), or has a line that format {FORMAT} does not allow"
                );
                return Err((1, format!("{file} {why}")));
            }
            Found::Checked(it) => it,
        };
        let module = &head.module;
        if is_under_prim(module) {
            return Err((
                1,
                format!(
                    "{file} is of {}: no input may declare a module under Prim",
                    text_name(module)
                ),
            ));
        } else if head.is_unfinished {
            (missing.said).push(format!(
                "{file} says that its module has holes, or declarations that were not admitted"
            ));
        }
        if let Some(project) = &asked.sources {
            project.verify(module, &head.library, &head.source)?;
            let first = missing
                .exports
                .entry(module.clone())
                .or_insert_with(|| head.exports.clone());
            if first != &head.exports {
                return Err((1, format!("{file}: conflicting exports for {module}")));
            }
            missing.seen.extend(
                head.seen
                    .drain(..)
                    .map(|(name, hashes)| (file.clone(), name, hashes)),
            );
        }
        for it in antt_native::ALL {
            if head.natives.split(' ').any(|named| named == it.name()) {
                natives.extend(it.requires().iter().copied().chain([it.name()]));
            }
        }
        if head.is_a_part {
            parts += 1;
        } else {
            // (steps that share a library each have its files)
            match missing.whole.get(module) {
                Some(first) if *first == head.items => copies += 1,
                Some(_) => {
                    let module = text_name(module);
                    let why =
                        format!("{file} is a second file of the module {module}, with other items");
                    return Err((1, why));
                }
                None => {
                    missing.whole.insert(module.clone(), head.items.clone());
                    modules.insert(module.clone(), all.len());
                }
            }
        }
        if modules.get(module) != Some(&all.len()) {
            head.items = Arc::default();
        }
        all.push((head, file));
        Ok(())
    })?;
    let lacked = on_threads(threads, &all, |(head, _)| {
        let named = head.imports.iter().chain(&head.saw);
        Vec::from_iter(named.filter(|it| !missing.whole.contains_key(*it)))
    });
    let mut wanted = BTreeMap::new();
    for ((head, file), lacked) in all.iter().zip(lacked) {
        wanted.extend(lacked.into_iter().map(|it| (it, (file, "names it"))));
        wanted
            .extend((head.is_a_part).then_some((&head.module, (file, "has its statements alone"))));
    }
    let said = |(it, (file, why)): (&String, _)| (it.clone(), format!("{file} {why}"));
    missing.wanted.extend(wanted.into_iter().map(said));
    let mut all = Vec::from_iter(all.into_iter().map(Some));
    let (parts, copies) = (counted(parts, "file"), counted(copies, "second file"));
    Ok(Input {
        at,
        modules: modules.values().filter_map(|&k| all[k].take()).collect(),
        natives,
        but: format!(
            "not checked: {parts} with statements alone, {copies} with the same items; not read: {not_read}"
        ),
    })
}

impl Input<'_> {
    /// The line to print. `left`: whether a proof met a limit. `last`: how many waited to the end.
    pub fn line(&self, left: bool, last: usize) -> String {
        let left = if left {
            ", but for the proofs named below"
        } else {
            ""
        };
        let last = match last {
            0 => String::new(),
            n => format!("; left for last: {}", counted(n, "large proof")),
        };
        let (at, modules) = (self.at, counted(self.modules.len(), "module"));
        format!("{at:?}: {modules} checked{left}{last}; {}", self.but)
    }

    /// Of each module, those of this input that it imports.
    fn imports(&self) -> Vec<Vec<usize>> {
        let place =
            HashMap::<_, usize>::from_iter(self.modules.iter().map(|it| &it.0.module).zip(0..));
        let its = |(it, _): &(Box<Head>, _)| {
            it.imports
                .iter()
                .filter_map(|it| place.get(it).copied())
                .collect()
        };
        self.modules.iter().map(its).collect()
    }

    pub fn wholes(&self) -> Vec<Whole<'_>> {
        let all = self.modules.iter().map(|it| &it.0).zip(self.imports());
        all.map(|(it, below)| (format!("{}.", it.module), &*it.items, it.count, below))
            .collect()
    }

    /// Has the session check the modules, each after those that it names, up to the first fault.
    pub fn check_in_layers(&self, g: &mut Globals, pool: &Pool) -> Result<(), Failed> {
        let (at, all) = (self.at, &self.modules);
        // (the order is a guess: under a wrong one a name is not found, and the load is refused)
        let (mut declares, mut uses) = (HashMap::<_, Vec<_>>::new(), Vec::new());
        for (k, (head, file)) in all.iter().enumerate() {
            let (own, named) = names_in(&head.items).map_err(|e| (1, format!("{file}: {e}")))?;
            let is_under = |name: &&str| {
                (name.strip_prefix(&head.module)).is_some_and(|it| it.starts_with('.'))
            };
            (own.into_iter().filter(is_under))
                .for_each(|it| declares.entry(it).or_default().push(k));
            uses.push(named);
        }
        let mut below = self.imports();
        for (k, below) in below.iter_mut().enumerate() {
            let named = uses[k].iter().filter_map(|it| declares.get(&**it));
            below.extend(named.flatten().filter(|&&j| j != k));
            below.sort_unstable();
            below.dedup();
        }
        let body = |&(_, k): &(usize, usize)| Body {
            bytes: &all[k].0.items,
            under: format!("{}.", all[k].0.module),
            items: all[k].0.count,
            called: &all[k].1,
        };
        let lacks = |it: &&str| !g.natives().iter().any(|on| on.1.name() == *it);
        let mut natives = self.natives.iter().any(lacks).then(|| self.natives.clone());
        (natives.iter_mut()).for_each(|it| it.extend(g.natives().iter().map(|it| it.1.name())));
        for layer in in_order(&below).chunk_by(|a, b| a.0 == b.0) {
            let mut s = Session::on_globals(&mut *g).taking_bodyless(Bodyless::Assumed);
            s.load_bodies(&Vec::from_iter(layer.iter().map(body)), pool).map_err(|e| {
                if let Some(all) = natives.as_ref().filter(|_| e.kind == FrontErrorKind::Parse) {
                    let all = Vec::from_iter(all.iter().copied()).join(",");
                    let why = format!("{at:?} has files that use native extensions which are not enabled, so pass --allow-native-ext {all} ({e})");
                    return (1, why);
                }
                let owner = (e.definition.as_ref()).and_then(|it| declares.get(&**it)?.last());
                refused(owner.map_or(&format!("{at:?}"), |&k| &all[k].1), e)
            })?;
        }
        Ok(())
    }
}
