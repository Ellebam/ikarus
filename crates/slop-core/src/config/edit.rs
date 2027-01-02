//! Writes one setting of this computer and leaves every other line of its file as it is.

use super::{MAX_CONFIG, invalid};
use crate::paths::{self, Paths};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
};
use toml::{Table, Value};

fn edited(text: &str, table: &str, key: &str, value: &Value) -> String {
    let mut lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let (section, wanted) = (format!("[{table}]"), format!("{key} = {value}"));
    let Some(head) = lines
        .iter()
        .position(|line| line.split('#').next().unwrap_or_default().trim() == section)
    else {
        let gap = if text.is_empty() { "" } else { "\n" };
        let end = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        return format!("{text}{end}{gap}{section}\n{wanted}\n");
    };
    let rest = lines[head + 1..].iter();
    let found = rest
        .take_while(|line| !line.trim_start().starts_with('['))
        .position(|line| {
            line.split('=')
                .next()
                .is_some_and(|name| name.trim() == key)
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

/// The file of the settings is missing, or has all its old lines and the new value.
pub fn set(paths: &Paths, table: &str, key: &str, value: Value) -> io::Result<()> {
    let dir = paths.config();
    let file = dir.join("config.toml");
    let before = paths::optional(&file, MAX_CONFIG)?;
    let text = String::from_utf8(before.clone().unwrap_or_default()).map_err(|_| invalid())?;
    let by_hand = || {
        io::Error::other(format!(
            "write `{key} = {value}` below `[{table}]` in {}/config.toml, then run this command again",
            paths.config_shown()
        ))
    };
    let mut wanted: Table = text.parse().map_err(|_| invalid())?;
    let entry = wanted
        .entry(table)
        .or_insert_with(|| Table::new().into())
        .as_table_mut()
        .ok_or_else(by_hand)?;
    if entry.insert(key.into(), value.clone()) == Some(value.clone()) {
        return Ok(());
    }
    let new = edited(&text, table, key, &value);
    // A new file would take the place of a link to the settings that a person keeps elsewhere.
    if new.parse::<Table>().ok() != Some(wanted) || file.is_symlink() {
        return Err(by_hand());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let mut tmp = paths::temporary()
        .prefix(&paths::temporary_name())
        .tempfile_in(&dir)?;
    tmp.write_all(new.as_bytes())?;
    let mode = file
        .metadata()
        .map_or(0o600, |meta| meta.permissions().mode());
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    tmp.as_file().sync_all()?;
    if paths::optional(&file, MAX_CONFIG)? != before {
        return Err(io::Error::other(
            "the settings changed meanwhile, run this command again",
        ));
    }
    tmp.persist(&file).map_err(|e| e.error)?;
    fs::File::open(&dir)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_other_line_stays() {
        let (home, place) = (tempfile::tempdir().unwrap(), Value::from("/new # place"));
        let paths = Paths::new(home.path()).unwrap();
        let file = paths.config().join("config.toml");
        let cases = [
            ("", "[paths]\ncellar = \"/new # place\"\n"),
            (
                "# a\n[x]\ny = 1",
                "# a\n[x]\ny = 1\n\n[paths]\ncellar = \"/new # place\"\n",
            ),
            (
                "[paths] # b\n  cellar = '~/old # c' # d\ns = '1'\n[x]\ncellar = 2\n",
                "[paths] # b\ncellar = \"/new # place\" # d\ns = '1'\n[x]\ncellar = 2\n",
            ),
            (
                "[paths]\ns = '1'\n\n[x]\n",
                "[paths]\ncellar = \"/new # place\"\ns = '1'\n\n[x]\n",
            ),
        ];
        for (before, after) in cases {
            let _ = fs::remove_file(&file);
            if !before.is_empty() {
                fs::write(&file, before).unwrap();
                fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
            }
            set(&paths, "paths", "cellar", place.clone()).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), after);
            let mode = file.metadata().unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, if before.is_empty() { 0o600 } else { 0o640 });
            set(&paths, "paths", "cellar", place.clone()).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), after);
        }
        // What cannot be edited line by line stays, and the answer names the line to write.
        for odd in ["paths = { s = '1' }\n", "paths.s = '1'\n"] {
            fs::write(&file, odd).unwrap();
            let told = set(&paths, "paths", "cellar", place.clone()).unwrap_err();
            assert!(told.to_string().contains("below `[paths]`"), "{told}");
            assert_eq!(fs::read_to_string(&file).unwrap(), odd);
        }
    }
}
