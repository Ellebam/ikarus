//! Writes the place of the notes into the settings and leaves every other line as it is.

use crate::repo::{Result, fail, usage};
use slop_core::paths::{self, Paths};
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::Path,
};

fn edited(text: &str, value: &str) -> String {
    let mut lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let wanted = format!("cellar = {value}");
    let Some(head) = lines
        .iter()
        .position(|line| line.split('#').next().unwrap_or_default().trim() == "[paths]")
    else {
        let gap = if text.is_empty() { "" } else { "\n" };
        let end = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        return format!("{text}{end}{gap}[paths]\n{wanted}\n");
    };
    let rest = lines[head + 1..].iter();
    let found = rest
        .take_while(|line| !line.trim_start().starts_with('['))
        .position(|line| {
            line.split('=')
                .next()
                .is_some_and(|key| key.trim() == "cellar")
        });
    match found {
        Some(at) => {
            let line = &mut lines[head + 1 + at];
            let old = line.split_once('=').map_or("", |(_, old)| old.trim_start());
            // What follows the old text, such as a remark of the person.
            let tail = old
                .chars()
                .next()
                .and_then(|quote| old[quote.len_utf8()..].split_once(quote))
                .map_or("", |(_, tail)| tail);
            *line = format!("{wanted}{tail}");
        }
        None => lines.insert(head + 1, wanted),
    }
    lines.join("\n") + "\n"
}

pub(super) fn write(paths: &Paths, place: &Path) -> Result<()> {
    let dir = paths.config();
    let file = dir.join("config.toml");
    let before = paths::optional(&file, 1024 * 1024)?;
    let text = String::from_utf8(before.clone().unwrap_or_default()).map_err(|_| usage())?;
    let place = place.to_str().filter(|s| !s.contains(char::is_control));
    let value =
        toml::Value::from(place.ok_or_else(|| fail("the name of this folder cannot be kept"))?);
    let by_hand = || {
        fail(&format!(
            "write `cellar = {value}` below `[paths]` in {}/config.toml, then run this command again",
            paths.config_shown()
        ))
    };
    let mut wanted: toml::Table = text.parse().map_err(|_| fail("invalid configuration"))?;
    let entry = wanted
        .entry("paths")
        .or_insert_with(|| toml::Table::new().into());
    let entry = entry.as_table_mut().ok_or_else(by_hand)?;
    if entry.insert("cellar".into(), value.clone()) == Some(value.clone()) {
        return Ok(());
    }
    let new = edited(&text, &value.to_string());
    if new.parse::<toml::Table>().ok() != Some(wanted) {
        return Err(by_hand());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    tmp.write_all(new.as_bytes())?;
    let mode = file
        .metadata()
        .map_or(0o600, |meta| meta.permissions().mode());
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    tmp.as_file().sync_all()?;
    if paths::optional(&file, 1024 * 1024)? != before {
        return Err(fail(
            "the settings changed meanwhile, run this command again",
        ));
    }
    tmp.persist(&file).map_err(|e| e.error)?;
    fs::File::open(&dir)?.sync_all()?;
    Ok(())
}
