use super::*;
use serde_json::{Value, json};
use slop_policy::hooks::{Delivered, agy_guard, agy_home, codex_guard, home_program, turn_end};

fn invalid() -> io::Error {
    io::Error::other("invalid home hook configuration, no changes")
}
fn load(path: &Path) -> io::Result<Value> {
    parents(path.parent().unwrap(), false)?;
    let Some(bytes) = existing(path)? else {
        return Ok(json!({}));
    };
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if !value.is_object() {
        return Err(invalid());
    }
    Ok(value)
}

/// The programs that our hooks have called, the one of today first.
const PROGRAMS: [&str; 3] = ["ikarus hook", "slop hook", "slopmeister-prompt"];
const NOTICE: &str = "~/.local/bin/{} notice";
const STATE: [&str; 2] = [
    "exec ~/.local/bin/{} state >/dev/null 2>&1",
    "~/.local/bin/{} state >/dev/null 2>&1; exit 0",
];
const NOTICE_SECONDS: u32 = 300;

fn notice(name: &str) -> String {
    NOTICE.replace("{}", &format!("{name} hook"))
}

/// The same hook of ours with this name of the program. Any other text is no hook of ours.
fn renamed(command: &str, name: &str) -> Option<String> {
    let form = STATE.iter().chain([&NOTICE]).find(|form| {
        let mut known = PROGRAMS.iter().map(|program| form.replace("{}", program));
        known.any(|known| known == command)
    })?;
    Some(form.replace("{}", &format!("{name} hook")))
}

/// Gives each hook of ours in a saved file this name of the program and changes nothing else.
pub(super) fn rename(value: &mut Value, name: &str) {
    match value {
        Value::Object(map) => map.values_mut().for_each(|value| rename(value, name)),
        Value::Array(list) => list.iter_mut().for_each(|value| rename(value, name)),
        Value::String(text) => {
            let guards = [codex_guard, agy_guard, |program: &str| {
                turn_end(program, true)
            }];
            let guard = guards.iter().find(|guard| {
                ["ikarus", "slop"]
                    .iter()
                    .any(|name| guard(&home_program(name)) == *text)
            });
            let new = guard.map(|guard| guard(&home_program(name)));
            if let Some(new) = new.or_else(|| renamed(text, name)) {
                *text = new;
            }
        }
        _ => {}
    }
}

// Apply the interactive approval timeout only at installation.
pub(super) fn claude(source: &Path, name: &str) -> io::Result<Vec<u8>> {
    let bytes = read(source, false)?;
    let mut settings: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    rewrite(&mut settings, name)?;
    Ok(serde_json::to_vec_pretty(&settings)?)
}

/// Gives each hook of ours this name of the program and keeps it once. Other hooks stay as they are.
pub(super) fn rewrite(settings: &mut Value, name: &str) -> io::Result<()> {
    let Some(hooks) = settings.get_mut("hooks") else {
        return Ok(());
    };
    for (event, groups) in hooks.as_object_mut().ok_or_else(invalid)? {
        let mut seen = Vec::new();
        let mut kept = Vec::new();
        for mut group in std::mem::take(groups.as_array_mut().ok_or_else(invalid)?) {
            let matcher = group.get("matcher").cloned();
            let hooks = group
                .get_mut("hooks")
                .and_then(Value::as_array_mut)
                .ok_or_else(invalid)?;
            let before = hooks.len();
            hooks.retain_mut(|hook| {
                let Some(command) = hook["command"].as_str().and_then(|s| renamed(s, name)) else {
                    return true;
                };
                if command == notice(name) {
                    if event != "PermissionRequest" {
                        return true;
                    }
                    hook["timeout"] = json!(NOTICE_SECONDS);
                }
                let one = (matcher.clone(), command.clone());
                hook["command"] = command.into();
                // The installer of an older release puts its hook beside the newer one.
                let new = !seen.contains(&one);
                seen.push(one);
                new
            });
            if before == 0 || !hooks.is_empty() {
                kept.push(group);
            }
        }
        *groups = Value::Array(kept);
    }
    Ok(())
}

/// The hooks that an installation writes, by agent tool and file.
pub fn delivered() -> io::Result<Vec<Delivered>> {
    let (_, source, _) = crate::render::workspace::PUBLIC
        .iter()
        .find(|(name, ..)| name.ends_with("claude/settings.json"))
        .ok_or_else(invalid)?;
    let mut claude: Value = serde_json::from_slice(source)?;
    rewrite(&mut claude, "ikarus")?;
    let mut native = json!({});
    codex(&mut native, Path::new(""), "ikarus")?;
    let agy = agy_home("ikarus")
        .into_iter()
        .filter_map(|(_, events)| events.as_object().cloned())
        .flatten()
        .collect();
    Ok(vec![
        ("codex", "~/.codex/hooks.json", native["hooks"].take()),
        ("agy", "~/.gemini/config/hooks.json", Value::Object(agy)),
        (
            "claude",
            "~/.orca/bots/<bot>/.claude/settings.json",
            crate::render::bots::hooks(&claude)?,
        ),
        ("claude", "~/.claude/settings.json", claude["hooks"].take()),
    ])
}

fn codex(value: &mut Value, path: &Path, name: &str) -> io::Result<Vec<(String, String)>> {
    let hooks = value
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("hooks")
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    let mut registrations = Vec::new();
    let guards = ["ikarus", "slop"].map(|name| codex_guard(&home_program(name)));
    for (event, native, command, timeout) in [
        (
            "PreToolUse",
            "pre_tool_use",
            codex_guard(&home_program(name)),
            30,
        ),
        (
            "PermissionRequest",
            "permission_request",
            notice(name),
            NOTICE_SECONDS,
        ),
    ] {
        let groups = hooks
            .entry(event)
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(invalid)?;
        if groups.iter().any(|g| !g["hooks"].is_array()) {
            return Err(invalid());
        }
        let mut wanted = json!({"hooks":[{"type":"command","command":command,"timeout":timeout}]});
        if event == "PreToolUse" {
            wanted["matcher"] = json!("^(apply_patch|Bash)$");
        }
        let ours = |g: &Value| {
            if g.get("matcher") != wanted.get("matcher")
                || g["hooks"].as_array().is_none_or(|h| h.len() != 1)
            {
                return false;
            }
            g["hooks"][0]["command"].as_str().is_some_and(|s| {
                if event == "PreToolUse" {
                    guards.iter().any(|guard| guard == s)
                        || s.starts_with("~/.local/bin/slopmeister-prompt guard ")
                } else {
                    PROGRAMS.iter().any(|old| NOTICE.replace("{}", old) == s)
                }
            })
        };
        let position = groups.iter().position(ours).unwrap_or(groups.len());
        groups.retain(|g| !ours(g));
        groups.insert(position, wanted.clone());
        registrations.push((
            format!(
                "{}:{native}:{position}:0",
                path.to_str().ok_or_else(invalid)?
            ),
            slop_policy::hooks::codex_hash(wanted, native),
        ));
    }
    Ok(registrations)
}

// Use parser spans so edits leave the user's comments and spelling intact.
fn set(
    text: &mut String,
    mut table: &mut toml::Table,
    path: &[&str],
    key: &str,
    value: toml::Value,
) -> io::Result<()> {
    for name in path {
        table = table
            .entry(*name)
            .or_insert(toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .ok_or_else(invalid)?;
    }
    if key == "trusted_hash"
        && table
            .get("enabled")
            .is_some_and(|v| v.as_bool() != Some(true))
    {
        return Err(io::Error::other("Codex hook disabled, review /hooks"));
    }
    if table.get(key) == Some(&value) {
        return Ok(());
    }
    let doc = toml::de::DeTable::parse(text).map_err(|_| invalid())?;
    let mut parent = None;
    let mut fields = Some(doc.get_ref());
    for name in path {
        parent = fields.and_then(|t| t.get(*name));
        fields = parent.and_then(|v| v.get_ref().as_table());
    }
    if let Some(old) = fields.and_then(|t| t.get(key)) {
        text.replace_range(old.span(), &value.to_string());
    } else if path.is_empty() {
        text.insert_str(0, &format!("{key} = {value}\n"));
    } else {
        let header = match path {
            ["features"] => "features".to_owned(),
            ["hooks", "state", id] => format!("hooks.state.{}", toml::Value::from(*id)),
            _ => return Err(invalid()),
        };
        match parent.map(|v| v.span()) {
            None => text.push_str(&format!("\n[{header}]\n{key} = {value}\n")),
            Some(span) if text[span.clone()].starts_with('{') => {
                let comma = if fields.is_some_and(|t| t.is_empty()) {
                    ""
                } else {
                    ", "
                };
                text.insert_str(span.start + 1, &format!("{key} = {value}{comma}"));
            }
            Some(span) if text[span.clone()].starts_with('[') => {
                let end = text[span.end..]
                    .find('\n')
                    .map_or(text.len(), |i| span.end + i);
                text.insert_str(end, &format!("\n{key} = {value}"));
            }
            _ => text.insert_str(0, &format!("{header}.{key} = {value}\n")),
        }
    }
    table.insert(key.into(), value);
    Ok(())
}

type Planned = (PathBuf, io::Result<(Snapshot, Vec<u8>)>);

/// Each file has its own result, so that one that cannot be read need not stop the others.
pub(super) fn plan(home: &Path, source: &Path, name: &str) -> [Planned; 3] {
    let codex_path = home.join(".codex/hooks.json");
    let agy_path = home.join(".gemini/config/hooks.json");
    let config = home.join(".codex/config.toml");
    let agy_plan = || {
        let before = Snapshot::inspect(&agy_path)?;
        let mut agy = load(&agy_path)?;
        if agy.as_object().unwrap().values().any(|v| !v.is_object()) {
            return Err(invalid());
        }
        for (key, hook) in agy_home(name) {
            agy[key] = hook;
        }
        Ok((before, serde_json::to_vec_pretty(&agy)?))
    };
    let mut registration = None;
    let mut codex_plan = || {
        let before = Snapshot::inspect(&codex_path)?;
        let mut hooks = load(&codex_path)?;
        registration = Some(codex(&mut hooks, &codex_path, name)?);
        Ok((before, serde_json::to_vec_pretty(&hooks)?))
    };
    let (agy, codex) = (agy_plan(), codex_plan());
    let config_plan = || {
        let before = Snapshot::inspect(&config)?;
        // Codex trusts a hook by its hash, so the settings need the hooks first.
        let registration =
            registration.ok_or_else(|| io::Error::other("needs .codex/hooks.json first"))?;
        Ok((before, settings(&config, source, registration)?))
    };
    let settings = config_plan();
    [(agy_path, agy), (codex_path, codex), (config, settings)]
}

pub(super) fn settings(
    config: &Path,
    source: &Path,
    registrations: Vec<(String, String)>,
) -> io::Result<Vec<u8>> {
    parents(config.parent().unwrap(), false)?;
    let mut text =
        String::from_utf8(existing(config)?.unwrap_or_default()).map_err(|_| invalid())?;
    let mut settings: toml::Table = toml::from_str(&text).map_err(|_| invalid())?;
    let template: toml::Table =
        toml::from_str(std::str::from_utf8(&read(source, false)?).map_err(|_| invalid())?)
            .map_err(|_| invalid())?;
    for (name, value) in template {
        if name == "features" {
            let features = value.as_table().ok_or_else(invalid)?;
            for (key, flag) in features {
                if !matches!(key.as_str(), "memories" | "omit_skill_descriptions") {
                    return Err(invalid());
                }
                set(&mut text, &mut settings, &["features"], key, flag.clone())?;
            }
        } else {
            if !matches!(
                name.as_str(),
                "model_context_window"
                    | "model_auto_compact_token_limit"
                    | "model_post_turn_compact_threshold_percent"
            ) {
                return Err(invalid());
            }
            set(&mut text, &mut settings, &[], &name, value)?;
        }
    }
    for (key, digest) in registrations {
        set(
            &mut text,
            &mut settings,
            &["hooks", "state", &key],
            "trusted_hash",
            digest.into(),
        )?;
    }
    if toml::from_str::<toml::Table>(&text).map_err(|_| invalid())? != settings {
        return Err(invalid());
    }
    Ok(text.into_bytes())
}

#[test]
fn registrations_preserve_others_and_their_trust() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let source = home.join("source");
    atomic(&source, b"[features]\nmemories=false", None).unwrap();
    let config = home.join(".codex/config.toml");
    atomic(
        &config,
        b"# my notes\nmodel = 'custom'  # chosen after testing\n[hooks.state.other]\ntrusted_hash='kept'\n[features] # local\nother=true",
        None,
    )
    .unwrap();
    let pinned =
        json!({"matcher":"^(apply_patch|Bash)$","hooks":[{"command":"/pinned/slop hook guard"}]});
    let own = json!({"hooks":[{"command":"~/ask.sh"}]});
    let hooks = home.join(".codex/hooks.json");
    atomic(
        &hooks,
        &serde_json::to_vec(&json!({"hooks":{"PreToolUse":[pinned],"PermissionRequest":[own]}}))
            .unwrap(),
        None,
    )
    .unwrap();
    let agy = home.join(".gemini/config/hooks.json");
    atomic(&agy, br#"{"other":{"keep":true}}"#, None).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&hooks, fs::Permissions::from_mode(0o644)).unwrap();
    let planned = |home: &Path, source: &Path| {
        plan(home, source, "ikarus").map(|(path, planned)| {
            let (before, bytes) = planned.unwrap();
            (path, before, bytes)
        })
    };
    let first = planned(&home, &source);
    for (file, _, bytes) in &first {
        atomic(file, bytes, existing(file).unwrap().as_deref()).unwrap();
    }
    assert_eq!(hooks.metadata().unwrap().mode() & 0o777, 0o644);
    let output = |(path, _, bytes)| (path, bytes);
    assert!(
        planned(&home, &source)
            .into_iter()
            .map(output)
            .eq(first.into_iter().map(output))
    );
    let saved = fs::read_to_string(&config).unwrap();
    assert!(saved.contains("# my notes\nmodel = 'custom'  # chosen after testing\n"));
    assert!(saved.contains("[features] # local\n"));
    let settings = crate::render::table(&config).unwrap();
    assert_eq!(
        settings["hooks"]["state"]["other"]["trusted_hash"].as_str(),
        Some("kept")
    );
    assert_eq!(settings["features"]["other"].as_bool(), Some(true));
    let kept = load(&hooks).unwrap();
    assert_eq!(kept["hooks"]["PreToolUse"][0], pinned);
    assert_eq!(kept["hooks"]["PermissionRequest"][0], own);
    assert_eq!(load(&agy).unwrap()["other"]["keep"], true);
    let key = format!("{}:pre_tool_use:1:0", hooks.display());
    assert!(
        settings["hooks"]["state"][&key]["trusted_hash"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );

    let mut disabled = settings;
    disabled["hooks"]["state"][&key]
        .as_table_mut()
        .unwrap()
        .insert("enabled".into(), false.into());
    let bytes = toml::to_string(&disabled).unwrap();
    fs::write(&config, &bytes).unwrap();
    assert!(
        plan(&home, &source, "ikarus")[2]
            .1
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("disabled")
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), bytes);
}

#[test]
fn notice_budget_changes_only_on_install() {
    let stage = tempfile::tempdir().unwrap();
    let root = crate::render::test_dist(&stage.path().canonicalize().unwrap());
    let source = root.join("claude/settings.json");
    let original = read(&source, false).unwrap();
    let raw: Value = serde_json::from_slice(&original).unwrap();
    let notice = &raw["hooks"]["PermissionRequest"][0]["hooks"][0];
    assert_eq!(notice["command"], super::hooks::notice("ikarus"));
    assert_eq!(notice["timeout"], 10);
    assert!(!raw["hooks"].to_string().contains("slopmeister-prompt"));
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let codex = home.join(".codex/hooks.json");
    let previous = json!({"hooks":[{"type":"command","command":NOTICE.replace("{}", "slopmeister-prompt"),"timeout":10}]});
    let mut legacy = json!({"hooks":{"PermissionRequest":[previous]}});
    rewrite(&mut legacy, "slop").unwrap();
    let keep = json!({"hooks":[{"type":"command","command":"other"}]});
    let start = json!({"hooks":{"PermissionRequest":[previous,keep,previous]}});
    atomic(&codex, &serde_json::to_vec(&start).unwrap(), None).unwrap();
    install(&home, &root.canonicalize().unwrap(), false, None, None).unwrap();
    let claude = load(&home.join(".claude/settings.json")).unwrap();
    let installed = load(&codex).unwrap();
    for tool in [&claude, &installed, &legacy] {
        let hook = &tool["hooks"]["PermissionRequest"][0]["hooks"][0];
        // No release is installed here, so nothing leads the second name to this program.
        assert_eq!(hook["command"], super::hooks::notice("slop"));
        assert_eq!(hook["timeout"], 300);
    }
    assert_eq!(installed["hooks"]["PermissionRequest"][1], keep);
    assert_eq!(
        installed["hooks"]["PermissionRequest"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(!claude.to_string().contains("slopmeister-prompt"));
    assert_eq!(read(&source, false).unwrap(), original);
}

#[test]
fn a_way_back_and_forward_leaves_each_hook_once() {
    let group = |matcher: &str, commands: &[&str]| {
        let hooks: Vec<_> = commands.iter().map(|c| json!({"command":c})).collect();
        json!({"matcher":matcher,"hooks":hooks})
    };
    let ours = |name: &str| STATE[1].replace("{}", &format!("{name} hook"));
    let (new, old) = (ours("ikarus"), ours("slop"));
    // The installer of an older release puts its hook beside the newer one.
    let mut settings = json!({"hooks":{"Stop":[
        group("a", &["~/own.sh", &new, "~/own.sh"]),
        group("a", &[&old]),
        group("b", &[&old]),
        group("a", &["~/own.sh", &old]),
        group("a", &[]),
    ]}});
    rewrite(&mut settings, "ikarus").unwrap();
    let once = json!([
        group("a", &["~/own.sh", &new, "~/own.sh"]),
        group("b", &[&new]),
        group("a", &["~/own.sh"]),
        group("a", &[]),
    ]);
    assert_eq!(settings["hooks"]["Stop"], once);
}
