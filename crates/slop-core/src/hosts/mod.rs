use crate::paths;
use serde_json::{Map, Value};
use std::io::{self, ErrorKind};
use std::path::Path;

const MAX_BYTES: u64 = 65536;
const MAX_ALIAS: usize = 32;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Bots,
    Board,
    Ikarus,
    Grove,
    AgentHosts,
}

impl Part {
    const ALL: [Self; 5] = [
        Self::Bots,
        Self::Board,
        Self::Ikarus,
        Self::Grove,
        Self::AgentHosts,
    ];
    fn key(self) -> &'static str {
        match self {
            Self::Bots => "bots",
            Self::Board => "board",
            Self::Ikarus => "ikarus",
            Self::Grove => "grove",
            Self::AgentHosts => "agent_hosts",
        }
    }
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid hosts file or alias")
}

fn alias(name: &str) -> io::Result<String> {
    if name.is_empty()
        || name.len() > MAX_ALIAS
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(invalid());
    }
    Ok(name.into())
}

/// The `[computer]` table of `config.toml`. It counts while `host` or `hosts.json` beside it is missing.
struct Computer {
    name: String,
    groups: Vec<String>,
}

fn computer(beside: &Path) -> io::Result<Option<Computer>> {
    let Some(bytes) = paths::optional(
        &beside.with_file_name("config.toml"),
        crate::config::MAX_CONFIG,
    )?
    else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
    let settings: toml::Table = text.parse().map_err(|_| invalid())?;
    let Some(table) = settings.get("computer") else {
        return Ok(None);
    };
    let name = table.get("name").and_then(|v| v.as_str());
    let groups = match table.get("groups") {
        Some(list) => list.as_array().ok_or_else(invalid)?.as_slice(),
        None => &[],
    };
    let groups = groups.iter().map(|v| {
        let known = |s: &&str| Part::ALL.iter().any(|part| part.key() == *s);
        Ok(v.as_str().filter(known).ok_or_else(invalid)?.to_owned())
    });
    Ok(Some(Computer {
        name: alias(name.ok_or_else(invalid)?)?,
        groups: groups.collect::<io::Result<_>>()?,
    }))
}

pub fn own(path: &Path) -> io::Result<String> {
    let bytes = match paths::read(path, MAX_ALIAS as u64 + 1, false) {
        // A link that leads nowhere is a broken name, not a missing one.
        Err(e) if e.kind() == ErrorKind::NotFound && !path.is_symlink() => {
            return computer(path)?.map(|c| c.name).ok_or(e);
        }
        result => result?,
    };
    let name = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
    alias(name.strip_suffix('\n').unwrap_or(name))
}

fn mapping(value: &Value) -> io::Result<Option<&Map<String, Value>>> {
    if value.is_null() {
        Ok(None)
    } else {
        value.as_object().map(Some).ok_or_else(invalid)
    }
}

pub fn read(path: &Path, part: Part) -> io::Result<Vec<String>> {
    let Some(bytes) = paths::optional(path, MAX_BYTES)? else {
        let listed = computer(path)?.filter(|c| c.groups.iter().any(|g| g == part.key()));
        return Ok(listed.map(|c| c.name).into_iter().collect());
    };
    let inventory: Map<String, Value> = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    let top = inventory.get("all").unwrap_or(&Value::Null);
    mapping(top)?;
    mapping(&top["hosts"])?;
    let nested = mapping(&top["children"])?.and_then(|v| v.get(part.key()));
    let group = match (nested, inventory.get(part.key())) {
        (Some(_), Some(_)) => return Err(invalid()),
        (Some(value), None) | (None, Some(value)) => value,
        (None, None) => return Ok(vec![]),
    };
    mapping(group)?;
    if mapping(&group["children"])?.is_some_and(|v| !v.is_empty()) {
        return Err(invalid());
    }
    let Some(hosts) = mapping(&group["hosts"])? else {
        return Ok(vec![]);
    };
    if part != Part::AgentHosts && hosts.len() > 1 {
        return Err(invalid());
    }
    hosts
        .iter()
        .map(|(name, vars)| {
            mapping(vars)?;
            alias(name)
        })
        .collect()
}

#[test]
fn the_settings_name_the_computer_until_its_own_files_do() {
    let dir = tempfile::tempdir().unwrap();
    let [host, inventory] = ["host", "hosts.json"].map(|name| dir.path().join(name));
    let put = |path: &Path, text: &str| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    };
    let settings = |text: &str| put(&dir.path().join("config.toml"), text);
    assert_eq!(own(&host).unwrap_err().kind(), ErrorKind::NotFound);
    settings("[features]\ncore = true\n");
    assert_eq!(own(&host).unwrap_err().kind(), ErrorKind::NotFound);
    assert!(read(&inventory, Part::Bots).unwrap().is_empty());

    settings("[computer]\nname = \"demo\"\ngroups = [\"agent_hosts\"]\n");
    assert_eq!(own(&host).unwrap(), "demo");
    assert_eq!(read(&inventory, Part::AgentHosts).unwrap(), ["demo"]);
    assert!(read(&inventory, Part::Bots).unwrap().is_empty());

    put(&host, "older\n");
    put(&inventory, r#"{"bots":{"hosts":{"older":{}}}}"#);
    assert_eq!(own(&host).unwrap(), "older");
    assert_eq!(read(&inventory, Part::Bots).unwrap(), ["older"]);
    assert!(read(&inventory, Part::AgentHosts).unwrap().is_empty());

    for wrong in [
        "[computer]\ngroups = []\n",
        "[computer]\nname = \"No Name\"\n",
        "[computer]\nname = \"demo\"\ngroups = [\"other\"]\n",
    ] {
        settings(wrong);
        std::fs::remove_file(&host).ok();
        assert_eq!(own(&host).unwrap_err().kind(), ErrorKind::InvalidData);
    }
    std::os::unix::fs::symlink(dir.path().join("gone"), &host).unwrap();
    settings("[computer]\nname = \"demo\"\n");
    assert!(own(&host).is_err());
}
