use super::*;
use slop_core::api::{
    paths::Paths,
    planets::{self, Names},
};

/// The display names in the planet files of this computer, shipped and private ones. It writes nothing. The shipped samples only show how a file looks, so their names stay out.
pub(crate) fn read(paths: &Paths) -> io::Result<Names> {
    let mut files: BTreeMap<String, Vec<u8>> = workspace::shipped()
        .into_iter()
        .map(|(key, bytes)| (key.to_owned(), bytes.to_owned()))
        .collect();
    let dir = paths.overlay_root()?.join("plots");
    crate::install::parents(&dir, false)?;
    if dir.try_exists()? {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let file = entry.path().join("plot.toml");
            if let Ok(key) = entry.file_name().into_string()
                && entry.file_type()?.is_dir()
                && file.symlink_metadata().is_ok()
            {
                files.insert(key, crate::quality::read(&file, false)?);
            }
        }
    }
    let mut names = Names::new();
    let samples = |key: &str| key.starts_with("example-") && !dir.join(key).exists();
    for (key, bytes) in files.iter().filter(|(key, _)| !samples(key)) {
        let wrong = |why: &str| io::Error::other(format!("planet {key:?}: {why}"));
        let data: toml::Table = std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| text.parse().ok())
            .ok_or_else(|| wrong("plot.toml is no valid TOML"))?;
        let Some(name) = data.get("plot").and_then(|plot| plot.get("display-name")) else {
            continue;
        };
        let name = name
            .as_str()
            .filter(|name| planets::visible(name))
            .ok_or_else(|| wrong("invalid display-name"))?;
        names.insert(key.clone(), name.into());
    }
    match planets::clash(&names, |key| files.contains_key(key)) {
        Some(why) => Err(io::Error::other(why)),
        None => Ok(names),
    }
}
