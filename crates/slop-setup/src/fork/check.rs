//! Looks at the code of the other project before it goes public. A file passes by its path and checksum alone.
use super::{FOLDER, bad};
use crate::quality::{self, Scan, git};
use regex::Regex;
use serde::Deserialize;
use slop_core::api::hex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs, io,
    os::unix::ffi::OsStrExt,
    path::Path,
    thread,
};

const REVIEWED: &str = "fork/reviewed.toml";
const OWN: &str = "private-reviewed.toml";
const BRAND: &str = "fork/brand.json";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Rule {
    Secret,
    Private,
    Licence,
    Name,
    /// An entry of the list itself is wrong, so no entry can let this through.
    #[serde(skip)]
    Reviewed,
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&format!("{self:?}").to_lowercase())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    sha256: String,
    rules: BTreeSet<Rule>,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    #[serde(default)]
    file: Vec<Entry>,
}

/// The files that a person has looked at, by their path in the release.
#[derive(Default)]
pub(crate) struct Reviewed {
    public: BTreeMap<String, Entry>,
    /// Entries for private words, because the public list would say which files match them.
    private: BTreeMap<String, Entry>,
}

impl Reviewed {
    /// The list of the repository, and the one beside the private words of this computer. Both can be missing.
    pub(crate) fn load(root: &Path, words: &Path) -> io::Result<Self> {
        let path = root.join(REVIEWED);
        let public = match path.symlink_metadata() {
            Ok(_) => entries(REVIEWED, quality::read(&path, false)?)?,
            Err(_) => BTreeMap::new(),
        };
        if public.values().any(|e| e.rules.contains(&Rule::Private)) {
            return Err(bad(format!(
                "{REVIEWED}: an entry names the rule private. This file is public and would tell which files match a private word. Put the entry into {OWN} beside the list of private words on your computer"
            )));
        }
        let path = words.with_file_name(OWN);
        if path.symlink_metadata().is_err() {
            return Ok(Self {
                public,
                private: BTreeMap::new(),
            });
        }
        let outside = || Ok(!path.canonicalize()?.starts_with(root.canonicalize()?));
        let data = match outside() {
            Ok(true) => quality::read(&path, true),
            Ok(false) => Err(bad("inside the repository")),
            Err(e) => Err(e),
        };
        let data = data.map_err(|_| {
            bad(format!(
                "{OWN} must be an owner-only file outside the repository, beside the list of private words"
            ))
        })?;
        let private = entries(OWN, data)?;
        let only = BTreeSet::from([Rule::Private]);
        if private.values().any(|e| e.rules != only) {
            return Err(bad(format!(
                "{OWN}: an entry may name only the rule private. Every computer needs the other rules, so they belong into {REVIEWED}"
            )));
        }
        Ok(Self { public, private })
    }

    pub(crate) fn allows(&self, path: &str, data: &[u8], rule: Rule) -> bool {
        let list = match rule {
            Rule::Private => &self.private,
            _ => &self.public,
        };
        list.get(path)
            .is_some_and(|e| e.rules.contains(&rule) && e.sha256 == hex::sha256(data))
    }

    /// The list of this computer serves all its checkouts, also those without the folder of the release.
    fn all(&self, release: bool) -> impl Iterator<Item = &Entry> {
        let own = self.private.values().filter(move |_| release);
        self.public.values().chain(own)
    }
}

/// Reads one list. Each entry has to be whole, because a half one could let more through than a person saw.
fn entries(name: &str, data: Vec<u8>) -> io::Result<BTreeMap<String, Entry>> {
    let text = String::from_utf8(data).map_err(|_| bad(format!("{name} is no text")))?;
    // The message of the parser can repeat a line of the file.
    let list: List = toml::from_str(&text).map_err(|e| {
        let line = e.span().map_or(0, |s| line(&text, s.start));
        bad(format!("{name}:{line}: {}", e.message()))
    })?;
    let mut files = BTreeMap::new();
    for (n, entry) in list.file.into_iter().enumerate() {
        let plain = |part: &str| !matches!(part, "" | "." | "..");
        let why = if !entry.path.split('/').all(plain) {
            "a path inside the release"
        } else if !hex::is_lower_hex(&entry.sha256, 64) {
            "a SHA-256 checksum"
        } else if entry.rules.is_empty() {
            "a rule"
        } else if entry.reason.trim().is_empty() {
            "a reason"
        } else if files.contains_key(&entry.path) {
            "only one entry for a path"
        } else {
            files.insert(entry.path.clone(), entry);
            continue;
        };
        return Err(bad(format!("{name}: entry {} needs {why}", n + 1)));
    }
    Ok(files)
}

fn line(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Shapes of secrets and of names. The rule looks at what a file says, never at its folder or kind.
const SHAPES: &[(Rule, &str, &str)] = &[
    (
        Rule::Secret,
        "looks like a private key",
        r"-----BEGIN [A-Z ]*PRIVATE KEY",
    ),
    (
        Rule::Secret,
        "looks like a token",
        r"(?x)
        (?i:gh[pousr]_[a-z0-9]{20,} | github_pat_[a-z0-9_]{20,}) |
        \b(?:AKIA|ASIA)[A-Z0-9]{16}\b | \bAIza[\w-]{35} | \bglpat-[\w-]{16,} |
        \bsk-[\w-]{24,} | \b[rs]k_(?:live|test)_[A-Za-z0-9]{16,} | \bxox[abeprs]-[\w-]{10,} |
        \bhooks\.slack\.com/services/T\w+/ | \bnpm_[A-Za-z0-9]{36} | \blin_(?:api|oauth)_\w{20,} |
        \bops_eyJ[\w-]{20,} | \beyJ[\w-]{10,}\.eyJ[\w-]{10,}\. | \bAGE-SECRET-KEY-1[A-Z0-9]{20,}",
    ),
    (
        Rule::Secret,
        "has a password in an address",
        r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s/:@'"`$<>{}]+:[^\s/@'"`$<>{}]+@"#,
    ),
    (
        Rule::Licence,
        "speaks of a licence with more conditions than ours",
        r"(?x)
        (?i:GNU\s+(?:Affero\s+|Lesser\s+|Library\s+)?General\s+Public\s+Licen[cs]e) |
        \b[AL]?GPL(?:v|-)[123]\b | (?i:Server\ Side\ Public\ Licen[cs]e | Business\ Source\ Licen[cs]e |
        Elastic\ Licen[cs]e | Commons\ Clause | Creative\ Commons) | \bCC-BY\b",
    ),
    (
        Rule::Name,
        "calls the app Orca",
        r#"(?x)
        (?i:product_?name | display_?name | bundle_?name | app_?name | application_?name | file_?description |
            \btitle | \bproduct)\w*['"]?\s*[:=,(]\s*(?:[\w.]+\([^()\n]{0,80}?)?['"`]Orca\b |
        \bset(?:Name|Title)\(\s*['"`]Orca\b | <title>[^<\n]*\bOrca\b | <string>Orca\b"#,
    ),
    (
        Rule::Name,
        "uses the system name of the makers",
        r"(?i)\b(?:com\.stably(?:ai)?|ai\.stably)\.[a-z]",
    ),
    (
        Rule::Name,
        "takes the links of Orca",
        r#"(?i)\bschemes?['"]?\s*[:=]\s*\[?\s*['"]orca['"]|setAsDefaultProtocolClient\(\s*['"]orca['"]"#,
    ),
    (
        Rule::Name,
        "names the makers of Orca",
        r#"\bStably\b|Lovecast|(?i:\b(?:author|publisher|maintainer|vendor)\w*['"]?\s*[:=]\s*['"]?stablyai\b)"#,
    ),
];

/// Licences that ask for no more than their text beside the files.
const FREE: &[&str] = &[
    "MIT",
    "MIT-0",
    "ISC",
    "0BSD",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "Apache-2.0",
    "Unlicense",
    "Zlib",
    "CC0-1.0",
    "OFL-1.1",
];

struct Look {
    scan: Option<Scan>,
    shapes: Vec<(Rule, &'static str, Regex)>,
    declared: Regex,
    names_one: Regex,
    copyright: Regex,
    known: Regex,
    licence_file: Regex,
    logo: Regex,
    brand: String,
}

/// One finding of a file, before all of one rule become one line.
type Hit = (Rule, usize, String);

/// The licence texts of a tree with their folder, and the holder that its first licence names.
struct Texts {
    holder: String,
    near: Vec<(String, String)>,
}

/// Names a file by its first bytes, because its ending can say anything.
fn media(data: &[u8]) -> Option<&'static str> {
    let starts = |s: &[u8]| data.starts_with(s);
    Some(match () {
        _ if starts(b"\x89PNG") || starts(b"GIF8") || starts(b"\xff\xd8\xff") => "picture",
        _ if starts(b"RIFF") && data.get(8..12) == Some(b"WEBP") => "picture",
        _ if starts(b"\0\0\x01\0") || starts(b"icns") => "picture",
        _ if starts(b"wOF") || starts(b"\0\x01\0\0") || starts(b"OTTO") => "font",
        _ if starts(b"ID3")
            || (starts(b"\xff") && data.get(1).is_some_and(|b| b & 0xe0 == 0xe0 && *b != 0xfe)) =>
        {
            "sound"
        }
        _ => return None,
    })
}

/// The text behind a mark for wide letters. Anybody can write that mark before plain bytes, so those count too.
fn wide(data: &[u8]) -> Option<String> {
    let order = match data {
        [0xff, 0xfe, ..] => u16::from_le_bytes,
        [0xfe, 0xff, ..] => u16::from_be_bytes,
        _ => return None,
    };
    let units = data[2..].chunks(2).map(|p| match p {
        [a, b] => order([*a, *b]),
        // Half a letter at the end is no text.
        _ => 0,
    });
    Some(String::from_utf16_lossy(&units.collect::<Vec<_>>()))
}

impl Look {
    fn new(root: &Path) -> io::Result<Self> {
        // A word border for all letters of the world takes the slow way through a file.
        let regex = |text: &str| {
            Regex::new(&text.replace(r"\b", r"(?-u:\b)")).map_err(|e| bad(e.to_string()))
        };
        let brand: serde_json::Value = serde_json::from_slice(
            &quality::read(&root.join(BRAND), false).map_err(|e| bad(format!("{BRAND}: {e}")))?,
        )?;
        let brand = brand["name"]
            .as_str()
            .ok_or_else(|| bad(format!("{BRAND} has no name")))?;
        Ok(Self {
            // Only a missing list lets the other rules go on. A list that is there and wrong stops all.
            scan: match quality::source()? {
                path if path.symlink_metadata().is_ok() => Some(quality::patterns(root, &path)?),
                _ => None,
            },
            shapes: SHAPES
                .iter()
                .map(|(rule, why, text)| Ok((*rule, *why, regex(text)?)))
                .collect::<io::Result<_>>()?,
            declared: regex(
                r#"(?im)SPDX-License-Identifier:[\s|]*([\w.+-]+(?:\s+(?:OR|AND|WITH)\s+[\w.+-]+)*)|(?:^|[{,])\s*(?:s\.)?["']?licen[cs]e["']?\s*[:=]\s*(?:\{\s*:type\s*=>\s*)?["']([^"'\n]{1,80})["']"#,
            )?,
            names_one: regex(
                r"[A-Z]{2}|[0-9]|(?i:propriet|commercial|licen[cs]ed|custom|other|none|see )",
            )?,
            copyright: regex(
                r"(?im)\bcopyright\s*(?:\(c\)|©)?\s*[0-9]{4}[-0-9, ]*(?:present)?[ ,]*(.*)$",
            )?,
            known: regex(
                r"(?ix)Permission\ is\ hereby\ granted,\ free\ of\ charge | Redistribution\ and\ use\ in\ source\ and\ binary |
                Permission\ to\ use,\ copy,\ modify,?\ and(?:/or)?\ distribute | Apache\ License | SIL\ OPEN\ FONT\ LICENSE |
                free\ and\ unencumbered\ software",
            )?,
            licence_file: regex(
                r"(?i)(?:^|/)(?:[\w-]+[-_])?(?:licen[cs]es?|copying|copyright|notices?|ofl|unlicense)(?:[-_]\w+)*(?:\.(?:txt|md))?$",
            )?,
            logo: regex(
                r"(?i)(?:^|/)(?:app-?icons?/[^/]*|[^/]*orca[^/]*|(?:\w+-)?icon(?:-\w+)*|favicon|logo)\.\w+$",
            )?,
            brand: brand.into(),
        })
    }

    /// Everything in one file, also in one that was looked at.
    fn file(&self, path: &str, data: &[u8], texts: &Texts) -> Vec<Hit> {
        let plain = String::from_utf8_lossy(data);
        let wide = wide(data);
        let kind = media(data);
        let mut hits: Vec<Hit> = vec![];
        for text in std::iter::once(&*plain).chain(wide.as_deref()) {
            self.text(text, &mut hits);
            self.licence(path, text, kind, texts, &mut hits);
        }
        let odd = |c: char| c == '\u{fffd}' || c.is_control() && !matches!(c, '\t' | '\n' | '\r');
        let packed = match &wide {
            Some(text) => text.contains(odd),
            None => data.contains(&0) || std::str::from_utf8(data).is_err(),
        };
        if kind.is_none() && packed {
            let why = "is packed or built, so this check cannot look inside";
            hits.push((Rule::Secret, 0, why.into()));
        }
        let drawn = kind == Some("picture")
            || ["<svg", "<?xml"]
                .iter()
                .any(|s| plain.trim_start().starts_with(s));
        if drawn && self.logo.is_match(path) {
            hits.push((Rule::Name, 0, "may be the logo of Orca".into()));
        }
        hits
    }

    fn text(&self, text: &str, hits: &mut Vec<Hit>) {
        if let Some(scan) = &self.scan {
            for (rule, at) in scan.hits(text.as_bytes()) {
                let why = match rule {
                    Rule::Private => "holds a private word",
                    _ => "looks like a token or a private key",
                };
                hits.push((rule, at, why.into()));
            }
        }
        for (rule, why, regex) in &self.shapes {
            for found in regex.find_iter(text) {
                // A copyright line has to name its holder.
                let start = text[..found.start()].rfind('\n').map_or(0, |n| n + 1);
                let own = text[start..].trim_start_matches(|c: char| !c.is_alphanumeric());
                if *why == "names the makers of Orca" && own.starts_with("Copyright") {
                    continue;
                }
                let why = match *why {
                    "calls the app Orca" => format!("{why}, ours is {}", self.brand),
                    why => why.into(),
                };
                hits.push((*rule, line(text, found.start()), why));
            }
        }
    }

    fn licence(
        &self,
        path: &str,
        text: &str,
        kind: Option<&str>,
        texts: &Texts,
        hits: &mut Vec<Hit>,
    ) {
        for found in self.declared.captures_iter(text) {
            let named = found.get(1).or(found.get(2)).expect("one of two groups");
            // The dot at the end of a sentence is no part of the name.
            let whole = named.as_str().trim().trim_end_matches('.');
            let words = whole.split([' ', '(', ')', '|', '/']);
            let mut words = words.filter(|w| !matches!(*w, "" | "OR" | "AND" | "WITH"));
            // The word for a licence in some language stands in the texts of the app, and names none.
            let label = found.get(1).is_none() && !self.names_one.is_match(whole);
            if !label && !words.all(|w| FREE.contains(&w)) {
                let why = "names a licence that is not on our list of free ones";
                hits.push((Rule::Licence, line(text, named.start()), why.into()));
            }
        }
        if self.licence_file.is_match(path) {
            if !self.known.is_match(text) {
                let why = "is a licence text that this check does not know";
                hits.push((Rule::Licence, 0, why.into()));
            }
            return;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let family = name.split(['-', '.']).next().unwrap_or(name).to_lowercase();
        let patch = text.starts_with("diff --git ") || text.starts_with("--- ");
        let foreign = match kind {
            Some("font" | "sound") => kind,
            _ if patch => Some("change to the code of others"),
            _ => None,
        };
        let mut beside = texts.near.iter().filter(|(dir, _)| path.starts_with(dir));
        if let Some(kind) = foreign {
            // Another font in the same folder can have the only text there.
            if !beside.any(|(_, text)| text.contains(&family)) {
                let why = format!("is a {kind} without a licence text that names it");
                hits.push((Rule::Licence, 0, why));
            }
        } else if beside.next().is_none() {
            for found in self.copyright.captures_iter(text) {
                if !texts.holder.is_empty() && !found[1].contains(&texts.holder) {
                    let why = "belongs to somebody else and has no licence text beside it";
                    let at = found.get(0).map_or(0, |m| m.start());
                    hits.push((Rule::Licence, line(text, at), why.into()));
                }
            }
        }
    }

    /// The rules that the name of a file breaks.
    fn named(&self, path: &str) -> BTreeSet<Rule> {
        let words = self.scan.iter().flat_map(|s| s.hits(path.as_bytes()));
        let shapes = self.shapes.iter();
        let shapes = shapes.filter(|(r, _, x)| *r == Rule::Secret && x.is_match(path));
        words.map(|h| h.0).chain(shapes.map(|s| s.0)).collect()
    }

    /// Reads the licence texts first, because other files are judged by them.
    fn texts(
        &self,
        names: &[String],
        read: impl Fn(&str) -> io::Result<Vec<u8>>,
    ) -> io::Result<(Texts, Option<Hit>)> {
        // A missing text shows as a tree without a licence.
        let top = read("LICENSE").unwrap_or_default();
        let top = String::from_utf8_lossy(&top);
        let holder = self.copyright.captures(&top);
        let holder = holder.map_or(String::new(), |c| c[1].trim().trim_end_matches('.').into());
        let mut near = vec![];
        for name in names
            .iter()
            .filter(|n| n.contains('/') && self.licence_file.is_match(n))
        {
            let dir = &name[..=name.rfind('/').expect("a folder")];
            // `Noto Sans` and `NotoSans` are the same name.
            let text = format!("{name}{}", String::from_utf8_lossy(&read(name)?)).to_lowercase();
            near.push((dir.to_owned(), text.replace([' ', '-'], "")));
        }
        let free =
            top.contains("Permission is hereby granted, free of charge") && !holder.is_empty();
        let why = "the whole tree needs its MIT licence with a holder here";
        Ok((
            Texts { holder, near },
            (!free).then(|| (Rule::Licence, 0, why.into())),
        ))
    }
}

/// All findings, by place. A file in an older commit is another place than the same path now.
#[derive(Default)]
struct Report {
    files: usize,
    found: BTreeMap<(Rule, String), Vec<(usize, String)>>,
}

impl Report {
    fn add(&mut self, place: &str, hits: Vec<Hit>) {
        for (rule, line, why) in hits {
            let key = (rule, place.to_owned());
            self.found.entry(key).or_default().push((line, why));
        }
    }

    fn finish(self, look: &Look) -> io::Result<String> {
        let mut lines = vec![];
        let mut count = BTreeMap::new();
        for ((rule, place), mut all) in self.found {
            all.sort();
            all.dedup();
            *count.entry(rule).or_insert(0) += 1;
            let place = match look.named(&place).is_empty() {
                false => "[redacted]".into(),
                true => place.escape_debug().to_string(),
            };
            let at = match all[0].0 {
                0 => String::new(),
                n => format!(":{n}"),
            };
            let mut why: Vec<&str> = vec![];
            for (_, text) in &all {
                if !why.contains(&text.as_str()) {
                    why.push(text);
                }
            }
            let more = match all.len() {
                1 => String::new(),
                n => format!(" ({n} places)"),
            };
            lines.push(format!("{place}{at}: {rule}: {}{more}", why.join(" and ")));
        }
        let files = self.files;
        if look.scan.is_none() {
            lines.push("The list of private words is missing on this computer, so nobody looked for them. See docs/context-layer.md.".into());
        } else if lines.is_empty() {
            return Ok(format!("nothing found in {files} files"));
        }
        let count: Vec<_> = count
            .iter()
            .map(|(rule, n)| format!("{n} {rule}"))
            .collect();
        if !count.is_empty() {
            lines.push(format!(
                "{} in {files} files. Look at each one, then see docs/orca-import.md.",
                count.join(", ")
            ));
        }
        Err(bad(lines.join("\n")))
    }
}

fn walk(top: &Path, dir: &Path, files: &mut Vec<String>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let name = path.strip_prefix(top).map_err(io::Error::other)?;
        let name = name
            .to_str()
            .ok_or_else(|| bad("a file name without UTF-8"))?;
        if item.file_type()?.is_dir() {
            // Git keeps its own data here, and no release can hold a folder of this name.
            if name != ".git" {
                walk(top, &path, files)?;
            }
        } else {
            files.push(name.to_owned());
        }
    }
    Ok(())
}

/// The bytes of a file or the target of a link. Nothing when the file is too large.
fn load(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let meta = path.symlink_metadata()?;
    if meta.is_symlink() {
        return Ok(Some(fs::read_link(path)?.as_os_str().as_bytes().to_vec()));
    }
    if meta.len() > quality::LIMIT as u64 {
        return Ok(None);
    }
    quality::read(path, false).map(Some)
}

struct Check<'a> {
    look: Look,
    reviewed: Reviewed,
    texts: Texts,
    place: Place<'a>,
}

/// Where the tree is, and the repository that tracks it when it is the folder of the release.
#[derive(Clone, Copy)]
struct Place<'a> {
    top: &'a Path,
    root: Option<&'a Path>,
}

impl Place<'_> {
    /// The name that a person sees.
    fn shown(&self, name: &str) -> String {
        match self.root {
            Some(_) => format!("{FOLDER}/{name}"),
            None => name.into(),
        }
    }

    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match (load(&self.top.join(name)), self.root) {
            (Err(e), Some(root)) if e.kind() == io::ErrorKind::NotFound => {
                git::staged(root, &self.shown(name))
                    .map(Some)
                    .map_err(|_| e)
            }
            (found, _) => found,
        }
    }
}

impl Check<'_> {
    /// What is left of a file after the list of the files that a person has looked at.
    fn open(&self, path: &str, data: Option<&[u8]>) -> Vec<Hit> {
        let mut hits = match data {
            Some(data) => self.look.file(path, data, &self.texts),
            None => vec![(Rule::Secret, 0, "is too large to look into".into())],
        };
        // Nobody can have looked into a file that is too large, so no entry counts for it.
        if let Some(data) = data {
            let mut rules = BTreeMap::new();
            hits.retain(|(rule, ..)| {
                !*rules
                    .entry(*rule)
                    .or_insert_with(|| self.reviewed.allows(path, data, *rule))
            });
        }
        // The name of a file goes public with it, and no entry may repeat a private word.
        for rule in self.look.named(path) {
            hits.push((rule, 0, "stands in the name of the file".into()));
        }
        hits
    }

    fn disk(&self, names: &[String], report: &mut Report) -> io::Result<()> {
        let one = |name: &String| {
            let data = self
                .place
                .read(name)
                .map_err(|e| bad(format!("{}: {e}", name.escape_debug())))?;
            Ok((name.clone(), self.open(name, data.as_deref())))
        };
        let workers = thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let found: Vec<io::Result<Vec<_>>> = thread::scope(|scope| {
            // Neighbours are alike, so each worker takes every eighth file instead of one block.
            let handles: Vec<_> = (0..workers)
                .map(|n| {
                    scope.spawn(move || names.iter().skip(n).step_by(workers).map(one).collect())
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a worker of the check"))
                .collect()
        });
        report.files += names.len();
        for part in found {
            for (name, hits) in part? {
                report.add(&self.place.shown(&name), hits);
            }
        }
        Ok(())
    }

    fn outgoing(&self, root: &Path, tracked: &[String], report: &mut Report) -> io::Result<()> {
        let (mut seen, mut staged) = (BTreeSet::new(), BTreeSet::new());
        let changed = git::outgoing(root, FOLDER, &mut |(commit, path, blob, data)| {
            let Some(name) =
                inside(path).filter(|_| seen.insert((path.to_owned(), blob.to_owned())))
            else {
                return Ok(());
            };
            report.files += 1;
            if commit.is_none() {
                staged.insert(name.to_owned());
            }
            let mut hits = self.open(name, data);
            let mut place = path.to_owned();
            if let Some(commit) = commit {
                // A name can be put right later. Everything else is public with the first push.
                hits.retain(|(rule, ..)| *rule != Rule::Name);
                place = format!("commit {commit}: {path}");
            }
            report.add(&place, hits);
            Ok(())
        })?;
        let here = |name: &&str| self.place.top.join(name).symlink_metadata().is_ok();
        let names = changed.iter().filter_map(|p| inside(p)).filter(here);
        let mut names: BTreeSet<String> = names.map(str::to_owned).collect();
        // Without its entry a file is open again, also when the file itself did not change.
        if git::differs(root, REVIEWED)? {
            names.extend(tracked.iter().filter(|n| !staged.contains(*n)).cloned());
        }
        self.disk(&names.into_iter().collect::<Vec<_>>(), report)
    }

    /// An entry without its file would stay forever, because nothing else speaks of it.
    fn entries(&self, release: bool, report: &mut Report) -> io::Result<()> {
        for entry in self.reviewed.all(release) {
            let path = &entry.path;
            let why = match self.place.read(path) {
                Ok(Some(data)) if hex::sha256(&data) == entry.sha256 => continue,
                Ok(_) => "the file is another one than the person looked at",
                Err(e) if e.kind() == io::ErrorKind::NotFound => "the file is gone",
                Err(e) => return Err(bad(format!("{}: {e}", path.escape_debug()))),
            };
            report.add(
                &self.place.shown(path),
                vec![(
                    Rule::Reviewed,
                    0,
                    format!("{why}, so change or remove its entry"),
                )],
            );
        }
        Ok(())
    }
}

/// Checks a whole tree, or without one everything that this branch brings into the folder of the release.
pub(super) fn run(root: &Path, tree: Option<&Path>) -> io::Result<String> {
    let mut names = vec![];
    let (top, own) = match tree {
        Some(tree) => {
            let top = tree
                .canonicalize()
                .map_err(|e| bad(format!("{}: {e}", tree.display())))?;
            walk(&top, &top, &mut names)?;
            (top, None)
        }
        None => {
            let tracked = git::tracked(root, FOLDER)?;
            names.extend(tracked.iter().filter_map(|n| inside(n)).map(str::to_owned));
            (root.join(FOLDER), Some(root))
        }
    };
    let place = Place {
        top: &top,
        root: own,
    };
    let look = Look::new(root)?;
    let (texts, missing) = look.texts(&names, |name| Ok(place.read(name)?.unwrap_or_default()))?;
    let reviewed = Reviewed::load(root, &quality::source()?)?;
    let check = Check {
        look,
        reviewed,
        texts,
        place,
    };
    let mut report = Report::default();
    if tree.is_some() {
        check.disk(&names, &mut report)?;
    } else {
        check.outgoing(root, &names, &mut report)?;
        // Before the import there is nothing that a licence or an entry could belong to.
        if names.is_empty() && report.files == 0 && check.reviewed.all(false).next().is_none() {
            return Ok(format!("no folder {FOLDER}/ here, so nothing to check"));
        }
    }
    let release = tree.is_some() || !names.is_empty();
    if release {
        report.add(&place.shown("LICENSE"), missing.into_iter().collect());
    }
    check.entries(release, &mut report)?;
    report.finish(&check.look)
}

/// The path in the release of a path in this repository.
pub(crate) fn inside(path: &str) -> Option<&str> {
    path.strip_prefix(FOLDER)?.strip_prefix('/')
}
