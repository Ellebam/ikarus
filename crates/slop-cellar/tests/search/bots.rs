use super::*;
use serde_json::{Value, json};

/// The word stands in the notes of two invented clients and of a third one without a planet.
const WORD: &str = "zanzibar";
const HOW: &str =
    "only the shared notes were searched, name one planet or project with --field <name>\n";
const NONE: &str =
    "only the shared notes were searched, because this folder belongs to no planet\n";

impl Home {
    /// The home of a bot as the app and the installer leave it.
    fn bot(&self, name: &str, plots: &[&str], all: bool) -> PathBuf {
        let record = json!({"id":name,"name":name,"plots":plots,"search_all_planets":all});
        self.bot_with(name, &record)
    }
    fn bot_with(&self, name: &str, record: &Value) -> PathBuf {
        let bot = self.path.join(".orca/bots").join(name);
        fs::create_dir_all(bot.join(".slop")).unwrap();
        fs::set_permissions(bot.join(".slop"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(bot.join("bot.json"), json!({"id":name}).to_string()).unwrap();
        let file = bot.join(".slop/bot.json");
        let mut record = record.clone();
        record["manifest"] = json!(self.list("# the list of bots\n"));
        fs::write(&file, record.to_string()).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
        self.receipt(&bot);
        bot
    }
    /// What the install notes about the record of this bot, beside those of the others.
    fn receipt(&self, bot: &Path) {
        let file = bot.join(".slop/bot.json");
        let sum = slop_core::api::hex::sha256(fs::read(&file).unwrap());
        let byte = |i: usize| u8::from_str_radix(&sum[2 * i..2 * i + 2], 16).unwrap();
        let sum: Vec<u8> = (0..32).map(byte).collect();
        let dir = self.path.join(".local/state/slop");
        fs::create_dir_all(&dir).unwrap();
        let list = dir.join("install.json");
        let old = fs::read(&list).unwrap_or_else(|_| b"{}".to_vec());
        let mut state: Value = serde_json::from_slice(&old).unwrap();
        state["files"][file.to_str().unwrap()] = json!(sum);
        fs::write(&list, state.to_string()).unwrap();
        fs::set_permissions(list, fs::Permissions::from_mode(0o600)).unwrap();
    }
    /// Writes the list of bots and gives its checksum.
    fn list(&self, text: &str) -> String {
        let file = self.path.join(".config/ikarus/overlay/bots.toml");
        self.overlay(file.parent().unwrap());
        fs::write(&file, text).unwrap();
        slop_core::api::hex::sha256(text.as_bytes())
    }
    fn overlay(&self, dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        for dir in [".config/ikarus", ".config/ikarus/overlay"] {
            fs::set_permissions(self.path.join(dir), fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    fn planet(&self, name: &str) {
        let dir = self.path.join(".config/ikarus/overlay/plots").join(name);
        self.overlay(&dir);
        fs::write(dir.join("plot.toml"), "[plot]\n").unwrap();
    }
}

/// Two invented clients with a planet, one without, two projects of the operator.
fn vault() -> Home {
    let h = Home::new();
    let index = INDEX.replace(
        "| The Pond |",
        "| The Lake | lake | CONTEXT.md |\n| The Moor | moor | CONTEXT.md |\n| The Pond |",
    );
    h.note("fields/_INDEX.md", &index);
    for field in ["pond", "lake", "moor", "garden", "kitchen"] {
        h.note(
            &format!("fields/{field}/note.md"),
            &format!("{WORD} {field}"),
        );
    }
    h.note("knowledge/shared.md", WORD);
    h.planet("pond");
    h.planet("lake");
    h
}

const SHARED_ONLY: [&str; 1] = ["knowledge/shared"];

fn found(a: &Answer, fields: &[&str]) {
    let mut wanted: Vec<_> = fields.iter().map(|f| format!("fields/{f}/note")).collect();
    wanted.extend(SHARED_ONLY.map(String::from));
    let mut notes = a.notes();
    notes.sort();
    wanted.sort();
    assert_eq!(notes, wanted, "{}", a.all());
}

#[test]
fn a_bot_finds_the_shared_notes_and_its_only_planet() {
    let h = vault();
    let (pond, lake) = (
        h.bot("heron", &["pond"], false),
        h.bot("otter", &["lake"], false),
    );
    found(&h.ask(&pond, &[WORD]), &["pond"]);
    found(&h.ask(&lake, &[WORD]), &["lake"]);
    found(&h.ask(&pond, &["--field", "pond", WORD]), &["pond"]);
    found(
        &h.ask(&pond, &["--field", "garden", WORD]),
        &["garden", "pond"],
    );
}

#[test]
fn a_bot_with_several_planets_names_one_for_each_question() {
    let h = vault();
    let bot = h.bot("heron", &["pond", "lake"], false);
    let none = h.ask(&bot, &[WORD]);
    found(&none, &[]);
    assert!(none.out.ends_with(HOW), "{}", none.out);
    for name in ["pond", "lake", "garden"] {
        let a = h.ask(&bot, &["--field", name, WORD]);
        found(&a, &[name]);
        assert!(!a.out.contains("--field"), "{}", a.out);
    }
}

#[test]
fn a_marked_bot_reads_any_planet_but_only_the_named_one() {
    let h = vault();
    for plots in [&[][..], &["pond"], &["pond", "garden"]] {
        let bot = h.bot("heron", plots, true);
        found(&h.ask(&bot, &["--field", "lake", WORD]), &["lake"]);
        found(&h.ask(&bot, &["--field", "pond", WORD]), &["pond"]);
    }
    // The private settings can be a link to a checkout.
    let (overlay, out) = (
        h.path.join(".config/ikarus/overlay"),
        h.path.join("checkout"),
    );
    fs::rename(&overlay, &out).unwrap();
    symlink(&out, &overlay).unwrap();
    let bot = h.bot("heron", &["pond"], true);
    found(&h.ask(&bot, &["--field", "lake", WORD]), &["lake"]);
    // The mark is no planet, so nothing is open without a name.
    let none = h.ask(&h.bot("heron", &[], true), &[WORD]);
    found(&none, &[]);
    assert!(none.out.ends_with(HOW), "{}", none.out);
    // The mark of one bot opens nothing for another one.
    let other = h.bot("otter", &["pond"], false);
    assert_eq!(h.ask(&other, &["--field", "lake", WORD]).code, 1);
}

#[test]
fn a_manager_without_mark_and_planets_gets_shared_notes_and_own_projects() {
    let h = vault();
    let bot = h.bot("heron", &[], false);
    let none = h.ask(&bot, &[WORD]);
    found(&none, &[]);
    assert!(none.out.ends_with(HOW), "{}", none.out);
    found(&h.ask(&bot, &["--field", "garden", WORD]), &["garden"]);
    assert_eq!(h.ask(&bot, &["--field", "pond", WORD]).code, 1);
}

#[test]
fn a_bot_is_refused_alike_for_a_closed_and_a_missing_field() {
    let h = vault();
    // A planet whose notes are only a link to those of another client.
    h.planet("link");
    symlink("moor", h.root().join("fields/link")).unwrap();
    for all in [false, true] {
        let bot = h.bot("heron", &["pond"], all);
        let refused = h.ask(&bot, &["--field", "missing", WORD]);
        assert_eq!((refused.code, refused.out.as_str()), (1, ""));
        let mut names = vec![
            "moor",
            "both",
            "The Lake",
            "Lake",
            "LAKE",
            "lake/",
            "./lake",
            "pond/../lake",
            "../fields/lake",
            "_INDEX.md",
            "..",
            ".",
            "",
            "link",
        ];
        if !all {
            names.push("lake");
        }
        for name in names {
            let a = h.ask(&bot, &["--field", name, WORD]);
            assert_eq!(
                (a.code, &a.out, &a.err),
                (refused.code, &refused.out, &refused.err),
                "{name:?}, all planets: {all}"
            );
        }
    }
}

#[test]
fn only_a_private_record_in_the_home_of_the_same_bot_counts() {
    let h = vault();
    let shared = |cwd: &Path, why: &str| {
        let a = h.ask(cwd, &[WORD]);
        assert_eq!((a.code, a.err.as_str()), (0, ""), "{why}");
        assert_eq!(a.notes(), SHARED_ONLY, "{why}");
        assert!(a.out.ends_with(NONE), "{why}: {}", a.out);
        assert_eq!(h.ask(cwd, &["--field", "pond", WORD]).code, 1, "{why}");
    };
    let full = json!({"id":"heron","plots":["pond"],"search_all_planets":true});
    let bot = h.bot_with("heron", &full);
    found(&h.ask(&bot, &[WORD]), &["pond"]);

    // The same files at every other place.
    let deep = bot.join("work");
    fs::create_dir(&deep).unwrap();
    shared(&deep, "a folder below the home");
    h.record(&deep, &deep.join(".slopmeister-config"), "pond");
    shared(&deep, "a made-up workspace below the home");
    for place in [".orca/bots/heron/inner", ".orca/other/heron", "bots/heron"] {
        let other = h.path.join(place);
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        fs::create_dir_all(other.join(".slop")).unwrap();
        fs::set_permissions(other.join(".slop"), fs::Permissions::from_mode(0o700)).unwrap();
        for file in ["bot.json", ".slop/bot.json"] {
            fs::copy(bot.join(file), other.join(file)).unwrap();
        }
        shared(&other, place);
    }

    // The release of before wrote no planets. Other forms come from no release.
    for (why, plots) in [
        ("an older record", None),
        ("a text", Some(json!("pond"))),
        ("a path", Some(json!(["pond", "../pond"]))),
        ("a number in the list", Some(json!([1]))),
    ] {
        let mut record = json!({"id":"heron","name":"heron","actions":{}});
        if let Some(plots) = plots {
            record["plots"] = plots;
        }
        h.bot_with("heron", &record);
        shared(&bot, why);
    }

    // Others could have written it.
    let file = bot.join(".slop/bot.json");
    h.bot_with("heron", &full);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    shared(&bot, "a loose record");
    h.bot_with("heron", &full);
    fs::set_permissions(bot.join(".slop"), fs::Permissions::from_mode(0o750)).unwrap();
    shared(&bot, "a loose folder");
    h.bot_with("heron", &full);
    let kept = bot.join("kept.json");
    fs::rename(&file, &kept).unwrap();
    symlink(&kept, &file).unwrap();
    shared(&bot, "a link to a record");
    fs::remove_file(&file).unwrap();
    shared(&bot, "no record");
    // The record of a workspace cannot stand in for it.
    h.record(&bot, &bot.join(".slopmeister-config"), "pond");
    shared(&bot, "a workspace record in the home of a bot");
}

#[test]
fn a_record_that_is_edited_or_out_of_date_opens_nothing_and_says_so() {
    let h = vault();
    let full = json!({"id":"heron","plots":["pond"],"search_all_planets":true});
    let bot = h.bot_with("heron", &full);
    let file = bot.join(".slop/bot.json");
    let good = fs::read(&file).unwrap();
    let told = |cwd: &Path, line: &str, why: &str| {
        let a = h.ask(cwd, &[WORD]);
        assert_eq!((a.code, a.notes()), (0, SHARED_ONLY.to_vec()), "{why}");
        assert!(a.out.ends_with(line), "{why}: {}", a.out);
        // With a name too, and in the same words whether the field exists or not.
        let [own, missing] = ["pond", "missing"].map(|f| h.ask(cwd, &["--field", f, WORD]));
        assert_eq!((own.code, own.out.as_str()), (1, ""), "{why}");
        assert!(own.err.ends_with(line), "{why}: {}", own.err);
        assert_eq!(own.err, missing.err, "{why}");
    };
    let edited = "because the record of this bot does not match its install, put it back with \
                  ikarus install --reset '.orca/bots/heron/.slop/bot.json'\n";
    let old = "because the record of this bot is out of date, run ikarus install if the list of \
               bots still names it for this computer\n";

    let mut more: Value = serde_json::from_slice(&good).unwrap();
    more["plots"] = json!(["pond", "moor"]);
    fs::write(&file, more.to_string()).unwrap();
    told(&bot, edited, "an edited record");
    fs::write(&file, "no record").unwrap();
    told(&bot, edited, "a broken record");
    fs::write(&file, &good).unwrap();
    found(&h.ask(&bot, &[WORD]), &["pond"]);

    // Both files of a bot in a folder that no install knows, so no reset can help.
    let copy = h.path.join(".orca/bots/copy");
    fs::create_dir_all(copy.join(".slop")).unwrap();
    fs::set_permissions(copy.join(".slop"), fs::Permissions::from_mode(0o700)).unwrap();
    for file in ["bot.json", ".slop/bot.json"] {
        fs::copy(bot.join(file), copy.join(file)).unwrap();
    }
    told(&copy, old, "a copied home");

    // An install leaves the record of a bot that the list does not name any more.
    h.list("# another list of bots\n");
    told(&bot, old, "a changed list");
    let list = h.path.join(".config/ikarus/overlay/bots.toml");
    fs::remove_file(&list).unwrap();
    told(&bot, old, "no list");
    // A linked checkout keeps it one folder deeper.
    h.bot_with("heron", &full);
    fs::create_dir(list.with_file_name("slop")).unwrap();
    fs::rename(&list, list.with_file_name("slop/bots.toml")).unwrap();
    found(&h.ask(&bot, &[WORD]), &["pond"]);
    fs::rename(list.with_file_name("slop/bots.toml"), &list).unwrap();

    // Another bot, or nobody, lives here now.
    for (why, id, app) in [
        ("another bot", json!("heron"), json!({"id":"otter"})),
        ("no ID at all", Value::Null, json!({})),
        ("an empty ID", json!(""), json!({"id":""})),
        ("a number", json!(1), json!({"id":1})),
    ] {
        let mut record = full.clone();
        record["id"] = id;
        h.bot_with("heron", &record);
        fs::write(bot.join("bot.json"), app.to_string()).unwrap();
        told(&bot, old, why);
    }
    h.bot_with("heron", &full);
    found(&h.ask(&bot, &[WORD]), &["pond"]);
    let receipts = h.path.join(".local/state/slop/install.json");
    fs::set_permissions(&receipts, fs::Permissions::from_mode(0o644)).unwrap();
    told(&bot, old, "a loose receipt");
    fs::remove_file(receipts).unwrap();
    told(&bot, old, "no receipt");
}

#[test]
fn a_link_to_the_home_of_a_bot_is_that_home() {
    let h = vault();
    let bot = h.bot("heron", &["pond"], false);
    let link = h.path.join("elsewhere");
    symlink(&bot, &link).unwrap();
    found(&h.ask(&link, &[WORD]), &["pond"]);
    let out = h.path.join("outside");
    fs::rename(&bot, &out).unwrap();
    symlink(&out, &bot).unwrap();
    assert_eq!(h.ask(&bot, &[WORD]).notes(), SHARED_ONLY);
}
