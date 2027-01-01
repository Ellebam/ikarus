use super::{host::row, probe, read};
use crate::units::former_name;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn vault(home: &Path, history: bool) -> Vec<String> {
    let vault = std::env::var_os("SLOPMEISTER_VAULT")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".slopmeister/vault"));
    if !history && !vault.exists() {
        return vec!["vault: ok, not configured".into()];
    }
    let mut readable = true;
    let mut notes = false;
    let mut queue = vec![vault.clone()];
    while let Some(path) = queue.pop() {
        let Ok(entries) = fs::read_dir(path) else {
            readable = false;
            break;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                readable = false;
                break;
            };
            let Ok(meta) = entry.metadata() else {
                readable = false;
                break;
            };
            if meta.is_dir() {
                queue.push(entry.path())
            }
            if meta.is_file() && entry.path().extension().is_some_and(|s| s == "md") {
                notes = true;
                #[cfg(target_os = "macos")]
                {
                    use std::os::macos::fs::MetadataExt;
                    readable &= meta.st_flags() & 0x40000000 == 0;
                }
                readable &= rustix::fs::access(entry.path(), rustix::fs::Access::READ_OK).is_ok();
            }
        }
        if !readable {
            break;
        }
    }
    let mut rows = vec![row(
        "vault",
        notes && vault.join("_system").is_dir(),
        "check vault link and notes",
    )];
    if history {
        rows.push(row(
            "vault-repository",
            home.join(".vault-git/obsidian.git/HEAD").is_file(),
            "check vault repository",
        ));
    }
    rows.push(if vault.is_dir() {
        row("vault-local", readable, "check local availability")
    } else {
        "vault-local: unknown, check vault".into()
    });
    rows
}

fn launchd(text: &str, continuous: bool) -> &'static str {
    let value = |key: &str| {
        text.lines()
            .filter_map(|s| s.trim().split_once(" = "))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    if value("runs")
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|n| n >= 3)
        && value("last exit code").is_some_and(|v| v != "0")
        && value("state") != Some("running")
    {
        "problem, restart loop"
    } else if continuous && value("state") != Some("running") {
        "problem, job stopped"
    } else {
        "ok"
    }
}

/// The files of the Drive sync, which a person installs by hand. So nobody else tells when they are
/// edited or of another version.
fn drive_files(home: &Path, pairs: [(&str, bool); 2]) -> String {
    macro_rules! asset {
        ($name:literal) => {
            include_bytes!(concat!("../../../../assets/home/", $name)).as_slice()
        };
    }
    let units = [
        asset!("systemd/drive-sync-vault.service"),
        asset!("systemd/drive-sync-vault.timer"),
        asset!("systemd/drive-sync-documents.service"),
        asset!("systemd/drive-sync-documents.timer"),
    ];
    let script = ".local/bin/slopmeister-drive-sync".to_owned();
    let mut files = vec![(script, asset!("drive/drive-sync.sh"))];
    for ((name, installed), own) in pairs.into_iter().zip(units.chunks(2)) {
        for (kind, bytes) in ["service", "timer"].into_iter().zip(own) {
            if installed {
                files.push((format!(".config/systemd/user/{name}.{kind}"), *bytes));
            }
        }
    }
    files.retain(|(file, own)| !read(&home.join(file), false).is_ok_and(|found| found == *own));
    let names: Vec<_> = files.iter().map(|(file, _)| format!("~/{file}")).collect();
    let fix = format!(
        "{} not as in this version, see docs/drive-access.md",
        names.join(", ")
    );
    row("drive-sync-files", names.is_empty(), &fix)
}

pub(super) fn rows(home: &Path, serve: bool, mainframe: bool) -> Vec<String> {
    let timers = ["ikarus-meter", "ikarus-weekly", "ikarus-starlog"];
    let notes = ["ikarus-mainframe", "ikarus-drive-mainframe"];
    let server = [
        "ikarus-collect",
        "ikarus-board-notify",
        "ikarus-holodeck-cleanup",
    ];
    let known = timers
        .into_iter()
        .chain(notes.into_iter().filter(|_| mainframe))
        .chain(server.into_iter().filter(|_| serve))
        .collect::<Vec<_>>();
    let former = known
        .iter()
        .map(|name| (former_name(name), *name))
        .collect::<Vec<_>>();
    let leftover = |old: &str, name: &str| {
        format!("{old}: problem, old name of {name}, run ikarus node units --check")
    };
    let uid = rustix::process::getuid().as_raw();
    let mut history = home.join(".vault-git/obsidian.git").exists();
    let mut rows = vec![];
    if cfg!(target_os = "macos") {
        let base = home.join("Library/LaunchAgents");
        if let Ok(files) = fs::read_dir(base) {
            for file in files.flatten() {
                let path = file.path();
                if path.extension().is_none_or(|v| v != "plist") {
                    continue;
                }
                let Some(label) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if label == "slop-cellar" {
                    rows.push(
                        "launchd:slop-cellar: problem, duplicate of local.vault-commit".into(),
                    );
                    continue;
                }
                if let Some((old, name)) = former.iter().find(|(old, _)| old == label) {
                    rows.push(format!("launchd:{}", leftover(old, name)));
                    continue;
                }
                if !matches!(
                    label,
                    "local.claude-remote-control" | "local.vault-commit" | "local.host-meter"
                ) && !known.contains(&label)
                {
                    continue;
                }
                let continuous = label == "local.claude-remote-control"
                    || read(&path, false).is_ok_and(|b| {
                        String::from_utf8_lossy(&b).contains("<key>KeepAlive</key><true/>")
                    });
                let status = probe("launchctl", &["print", &format!("gui/{uid}/{label}")])
                    .map_or("problem, check launchd", |b| {
                        launchd(&String::from_utf8_lossy(&b), continuous)
                    });
                rows.push(format!("launchd:{label}: {status}"));
            }
        }
    } else {
        let dir = home.join(".config/systemd/user");
        let installed = |name: &str| {
            ["timer", "service"]
                .iter()
                .any(|ext| dir.join(format!("{name}.{ext}")).exists())
        };
        let sync = home.join(".local/bin/slopmeister-drive-sync");
        let drive = installed("drive-sync-vault");
        let documents = installed("drive-sync-documents");
        let phone = installed("claude-remote-control");
        let meter = installed("slopmeister-host-meter");
        let sweep = installed("vault-commit");
        history |= sweep;
        let units = known
            .into_iter()
            .filter(|name| installed(name))
            .collect::<Vec<_>>();
        let old = former
            .iter()
            .filter(|(old, _)| installed(old))
            .map(|(old, name)| format!("systemd:{}", leftover(old, name)))
            .collect::<Vec<_>>();
        if history || drive || documents || phone || meter || !units.is_empty() || !old.is_empty() {
            rows.push(
                match probe(
                    "loginctl",
                    &["show-user", &uid.to_string(), "-p", "Linger", "--value"],
                ) {
                    Some(s) => row("linger", s.trim_ascii() == b"yes", "check user lingering"),
                    None => "linger: unknown, check loginctl".into(),
                },
            );
        }
        let legacy = [
            (
                phone,
                "systemd:claude-remote-control",
                "claude-remote-control",
            ),
            (meter, "host-meter", "slopmeister-host-meter"),
            (sweep, "vault-sweep", "vault-commit"),
            (drive, "vault-sync", "drive-sync-vault"),
            (documents, "documents-sync", "drive-sync-documents"),
        ];
        let legacy = legacy
            .into_iter()
            .filter(|(enabled, _, _)| *enabled)
            .map(|(_, name, unit)| (name.to_owned(), unit));
        for (name, unit) in legacy.chain(
            units
                .into_iter()
                .map(|unit| (format!("systemd:{unit}"), unit)),
        ) {
            let service = format!("{unit}.service");
            let target = if matches!(
                unit,
                "claude-remote-control" | "ikarus-collect" | "ikarus-board-notify"
            ) {
                service.clone()
            } else {
                format!("{unit}.timer")
            };
            let check = |query: &str, file: &str, wanted: &[u8]| {
                probe("systemctl", &["--user", query, file])
                    .is_some_and(|b| b.trim_ascii() == wanted)
            };
            let ok = check("is-active", &target, b"active")
                && check("is-enabled", &target, b"enabled")
                && !check("is-failed", &service, b"failed");
            rows.push(row(&name, ok, "check the user service"));
        }
        rows.extend(old);
        if drive || documents {
            rows.push(row(
                "vault-delete-guard",
                read(&sync, false)
                    .is_ok_and(|b| String::from_utf8_lossy(&b).contains("--max-delete")),
                "check sync deletion limit",
            ));
            rows.push(drive_files(
                home,
                [
                    ("drive-sync-vault", drive),
                    ("drive-sync-documents", documents),
                ],
            ));
        }
    }
    if mainframe {
        rows.extend(vault(home, history));
    }
    rows
}

#[test]
fn detects_restarting_jobs_without_reading_log_contents() {
    let text = "state = waiting\nruns = 4\nlast exit code = 1";
    assert!(launchd(text, true).contains("restart loop"));
    assert_eq!(
        launchd("state = running\nruns = 40\nlast exit code = 1", true),
        "ok"
    );
    assert_eq!(
        launchd("state = waiting\nruns = 5\nlast exit code = 0", false),
        "ok"
    );
}
