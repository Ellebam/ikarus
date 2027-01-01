//! From the list of bots over the install to the answer of a search, with two invented clients.
use super::*;
use serde_json::{Value, json};

const WORD: &str = "zanzibar";

fn install(s: &Sandbox, args: &[&str]) -> String {
    run_install(s.command(binary::slop(s)), args)
}

fn list(h: &Path, mark: &str) {
    let bot = |name: &str, plots: &str, more: &str| {
        format!(
            "[[bots]]\nname=\"{name}\"\nhost=\"test\"\nrole=\"manager\"\nplots=[{plots}]\n\
             skills=[]\ntool=\"claude\"\nmodel=\"default\"\njob=\"job.md\"\n{more}"
        )
    };
    let bots = [
        bot("Heron", "\"pond\"", mark),
        bot("Otter", "\"lake\",\"moor\"", ""),
        bot("Chief", "", mark),
    ];
    let head = "version=1\nglobal=\"job.md\"\nshared=\"job.md\"\n";
    let text = format!("{head}{}", bots.concat());
    put(h, ".config/slop/overlay/bots.toml", text.as_bytes());
}

fn setup() -> Sandbox {
    let s = Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let h = s.home();
    put(h, ".config/slop/host", b"test\n");
    put(h, ".config/slop/overlay/job.md", b"Look after the planets.");
    for name in ["Heron", "Otter", "Chief"] {
        let record = json!({"id":name,"name":name}).to_string();
        put(h, &format!(".orca/bots/{name}/bot.json"), record.as_bytes());
    }
    for plot in ["pond", "lake", "moor"] {
        let file = format!(".config/slop/overlay/plots/{plot}/plot.toml");
        put(h, &file, b"[plot]\n");
        let note = format!(".slop/cellar/fields/{plot}/note.md");
        put(h, &note, WORD.as_bytes());
    }
    let overlay = h.join(".config/slop/overlay");
    fs::set_permissions(overlay, fs::Permissions::from_mode(0o700)).unwrap();
    put(h, ".slop/cellar/knowledge/shared.md", WORD.as_bytes());
    put(h, "dist/claude/CLAUDE.md", b"global");
    put(h, "dist/claude/skills/demo/SKILL.md", b"skill");
    for hook in ["bot-housekeeping-hook.sh", "notes-after-compaction.sh"] {
        put(h, &format!("plots/home/claude/{hook}"), b"hook");
    }
    list(h, "");
    s
}

/// The fields whose notes are in the answer, or none when it is refused.
fn search(s: &Sandbox, bot: &str, field: &str) -> Option<Vec<String>> {
    let mut cmd = s.command(binary::slop(s));
    cmd.current_dir(s.home().join(".orca/bots").join(bot))
        .args(["mainframe", "search", WORD]);
    if !field.is_empty() {
        cmd.args(["--field", field]);
    }
    let out = cmd.output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let fields = text.lines().filter_map(|l| l.strip_prefix("fields/"));
    let fields = fields.map(|l| l.split('/').next().unwrap().to_owned());
    out.status.success().then(|| fields.collect())
}

fn record(s: &Sandbox, bot: &str) -> Value {
    let file = s.home().join(".orca/bots").join(bot).join(".slop/bot.json");
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

#[test]
fn a_bot_searches_what_the_list_gives_it() {
    let s = setup();
    install(&s, &[]);
    let found = |field: &str| Some(vec![field.to_owned()]);
    assert_eq!(search(&s, "Heron", ""), found("pond"));
    assert_eq!(search(&s, "Heron", "lake"), None);
    assert_eq!(search(&s, "Otter", ""), Some(vec![]));
    assert_eq!(search(&s, "Otter", "lake"), found("lake"));
    assert_eq!(search(&s, "Otter", "moor"), found("moor"));
    assert_eq!(search(&s, "Otter", "pond"), None);
    assert_eq!(search(&s, "Chief", "pond"), None);
    let before = ["Heron", "Otter", "Chief"].map(|bot| record(&s, bot));

    list(s.home(), "search_all_planets=true\n");
    let preview = install(&s, &["--diff"]);
    assert!(preview.contains("search_all_planets"), "{preview}");
    install(&s, &[]);
    for field in ["pond", "lake", "moor"] {
        assert_eq!(search(&s, "Heron", field), found(field));
        assert_eq!(search(&s, "Chief", field), found(field));
    }
    assert_eq!(search(&s, "Otter", "pond"), None);
    // The mark changes only itself, apart from the checksum of the list.
    for (bot, mut old) in ["Heron", "Otter", "Chief"].into_iter().zip(before) {
        let new = record(&s, bot);
        assert_eq!(new["search_all_planets"], json!(bot != "Otter"));
        for key in ["search_all_planets", "manifest"] {
            old[key] = new[key].clone();
        }
        assert_eq!(new, old);
    }
}

#[test]
fn an_edited_record_opens_nothing_until_it_is_put_back() {
    let s = setup();
    install(&s, &[]);
    let file = s.home().join(".orca/bots/Heron/.slop/bot.json");
    let mut edited = record(&s, "Heron");
    edited["plots"] = json!(["pond", "lake"]);
    fs::write(&file, edited.to_string()).unwrap();
    // The install names the edited file and leaves it alone, so the search must not trust it.
    assert!(install(&s, &[]).contains("review replacement .orca/bots/Heron/.slop/bot.json"));
    assert_eq!(record(&s, "Heron"), edited);
    for field in ["lake", "pond"] {
        assert_eq!(search(&s, "Heron", field), None);
    }
    assert_eq!(search(&s, "Heron", ""), Some(vec![]));
    assert_eq!(search(&s, "Otter", "lake"), Some(vec!["lake".into()]));

    // The command in the answer, as a shell reads it, brings the bot back.
    let mut cmd = s.command(binary::slop(&s));
    cmd.current_dir(s.home().join(".orca/bots/Heron"));
    let out = cmd.args(["mainframe", "search", WORD]).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let args = text
        .trim_end()
        .split_once("put it back with ikarus ")
        .unwrap();
    let script = format!("\"$SLOP\" {}", args.1);
    let mut cmd = s.command("/bin/sh");
    cmd.env("SLOP", binary::slop(&s));
    assert!(cmd.args(["-c", &script]).status().unwrap().success());
    assert_eq!(search(&s, "Heron", ""), Some(vec!["pond".into()]));
}

#[test]
fn a_bot_that_leaves_the_list_loses_the_notes() {
    let s = setup();
    list(s.home(), "search_all_planets=true\n");
    install(&s, &[]);
    assert_eq!(search(&s, "Chief", "lake"), Some(vec!["lake".into()]));
    let file = s.home().join(".config/slop/overlay/bots.toml");
    let text = fs::read_to_string(&file).unwrap();
    // Removed from the list, and moved to another computer.
    let moved = text.replace("\"Heron\"\nhost=\"test\"", "\"Heron\"\nhost=\"other\"");
    let (kept, _) = moved.rsplit_once("[[bots]]").unwrap();
    fs::write(&file, kept).unwrap();
    install(&s, &[]);
    for bot in ["Chief", "Heron"] {
        assert_eq!(search(&s, bot, "lake"), None, "{bot}");
        assert_eq!(search(&s, bot, ""), Some(vec![]), "{bot}");
    }
    assert_eq!(search(&s, "Otter", "lake"), Some(vec!["lake".into()]));
}
