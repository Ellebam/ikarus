use super::*;
use slop_core::api::hex::sha256;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Invented Makers\n\nPermission is hereby granted, free of charge, to any person\n";

/// The entries for private words, beside the list of these words.
const OWN: &str = "private-reviewed.toml";

/// A private key that no scan of this repository finds in the source of this test.
fn key() -> String {
    format!("-----BEGIN {} KEY-----\nMIISYNTHETIC\n", "PRIVATE")
}

fn token() -> String {
    format!("gh{}_{}", "p", "Synthetic1".repeat(4))
}

/// A repository of ours with a brand, and an invented release without a fault in the folder `tree` beside it.
fn start() -> (Setup, PathBuf) {
    let mut t = Setup::new();
    t.cwd = t.root.join("ours");
    put(t.root.join("patterns"), "SYNTHETIC_99\n");
    put(t.cwd.join("fork/brand.json"), r#"{"name": "Ikarus"}"#);
    t.git(&["init", "-qb", "main"]);
    t.git(&["add", "."]);
    t.git(&["commit", "-qm", "Start"]);
    t.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let head = ["refs/remotes/origin/HEAD", "refs/remotes/origin/main"];
    t.git(&["symbolic-ref", head[0], head[1]]);
    t.git(&["switch", "-qc", "candidate"]);
    let tree = t.root.join("tree");
    fill(&tree);
    (t, tree)
}

fn fill(tree: &Path) {
    put(tree.join("LICENSE"), MIT);
    put(
        tree.join("README.md"),
        "Orca runs agents. Copyright 2026 Invented Makers\n",
    );
    put(
        tree.join("package.json"),
        "{\n  \"name\": \"orca\",\n  \"license\": \"(MIT OR Apache-2.0)\"\n}\n",
    );
    put(
        tree.join("src/app.ts"),
        "const orcaHome = '.orca' // Orca keeps its files here\nconst de = { license: 'Lizenz' }\n",
    );
    put(tree.join("src/other.png"), b"\x89PNG\r\n\x1a\n\0\0");
}

/// What the check prints, which must be a refusal.
#[track_caller]
fn refusal(t: &Setup, args: &[&str]) -> String {
    let out = t.cmd(&t.slop).args(args).output().unwrap();
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(!out.status.success(), "{args:?} passed");
    assert!(!text.contains("SYNTHETIC"), "{text}");
    text
}

fn entry(path: &str, data: impl AsRef<[u8]>, rules: &str) -> String {
    let sum = sha256(data.as_ref());
    format!(
        "[[file]]\npath = \"{path}\"\nsha256 = \"{sum}\"\nrules = [{rules}]\nreason = \"Invented\"\n\n"
    )
}

#[test]
fn each_kind_of_fault_is_found_in_a_release() {
    let (t, tree) = start();
    let folder = tree.to_str().unwrap();
    let all = ["fork", "check", folder];
    assert!(t.ok(&all).contains("nothing found in 5 files"));

    let wide = |text: &str| {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xff, 0xfe].into_iter().chain(units).collect::<Vec<u8>>()
    };
    let token = token();
    let text = |s: &str| s.as_bytes().to_vec();
    let faults: Vec<(&str, Vec<u8>, &str)> = vec![
        // Secrets, also in one line with escaped ends, behind a zero byte and in wide letters.
        (
            "a.pem",
            text(&key()),
            "a.pem:1: secret: looks like a private key",
        ),
        (
            "b.js",
            format!("x = '{}'", key().replace('\n', "\\n")).into(),
            "b.js:1: secret: looks like a private key",
        ),
        (
            "c.txt",
            format!("one\n{token}\n").into(),
            "c.txt:2: secret: looks like a token",
        ),
        (
            "d.bin",
            format!("\0{token}").into(),
            "d.bin: secret: is packed or built, so this check cannot look inside and looks like a token",
        ),
        (
            "e.txt",
            wide(&format!("one\n{token}")),
            "e.txt:2: secret: looks like a token",
        ),
        (
            "f.yml",
            format!("url: https://someone:{}@example.test/", "SYNTHETIC").into(),
            "f.yml:1: secret: has a password in an address",
        ),
        (
            "g.gz",
            b"\x1f\x8b\x08\0\xff\xfe".to_vec(),
            "g.gz: secret: is packed or built",
        ),
        // Private words.
        (
            "h.md",
            text("one\nSYNTHETIC_99\n"),
            "h.md:2: private: holds a private word",
        ),
        (
            "h.txt",
            wide("one\nSYNTHETIC_99\n"),
            "h.txt:2: private: holds a private word",
        ),
        // A mark for wide letters before plain ones, or before packed data.
        (
            "marked.txt",
            [b"\xff\xfe", token.as_bytes()].concat(),
            "marked.txt:1: secret: looks like a token",
        ),
        (
            "marked.md",
            b"\xfe\xffSYNTHETIC_99".to_vec(),
            "marked.md:1: private: holds a private word",
        ),
        (
            "marked.bin",
            b"\xff\xfe\x01\0\x02\0".to_vec(),
            "marked.bin: secret: is packed or built",
        ),
        (
            "odd.bin",
            b"\xff\xfea\0b".to_vec(),
            "odd.bin: secret: is packed or built",
        ),
        (
            "other.txt",
            [
                b"\xfe\xff\0\n",
                token
                    .encode_utf16()
                    .flat_map(u16::to_be_bytes)
                    .collect::<Vec<u8>>()
                    .as_slice(),
            ]
            .concat(),
            "other.txt:2: secret: looks like a token",
        ),
        // Licences.
        (
            "i/package.json",
            text("{\n  \"license\": \"LGPL-3.0-only\"\n}"),
            "i/package.json:2: licence: names a licence that is not on our list",
        ),
        (
            "small.json",
            text("{\"name\":\"a\",\"license\":\"Proprietary\"}"),
            "small.json:1: licence: names a licence",
        ),
        (
            "j.rs",
            text("// SPDX-License-Identifier: MIT OR SSPL-1.0\n"),
            "j.rs:1: licence: names",
        ),
        (
            "k/LICENSE",
            text("All rights reserved.\n"),
            "k/LICENSE: licence: is a licence text that this check does not know",
        ),
        (
            "l/NOTICE.md",
            text("This part is under the GNU General Public License\n"),
            "and speaks of a licence with more conditions than ours",
        ),
        (
            "m.c",
            text("/* Copyright (c) 2019 Somebody Else */\n"),
            "m.c:1: licence: belongs to somebody else",
        ),
        (
            "n/Some-Font.ttf",
            b"wOF2\0\0".to_vec(),
            "n/Some-Font.ttf: licence: is a font without",
        ),
        (
            "o.mp3",
            b"ID3\x04\0".to_vec(),
            "o.mp3: licence: is a sound without",
        ),
        (
            "p.patch",
            text("diff --git a/x b/x\n"),
            "p.patch: licence: is a change to the code of others",
        ),
        // The name.
        (
            "q.json",
            text("{\"productName\": \"Orca\"}"),
            "q.json:1: name: calls the app Orca, ours is Ikarus",
        ),
        (
            "r.html",
            text("<title>Welcome to Orca</title>"),
            "r.html:1: name: calls the app Orca",
        ),
        (
            "s.ts",
            text("const id = 'com.stablyai.orca'"),
            "s.ts:1: name: uses the system name of the makers",
        ),
        (
            "t.ts",
            text("app.setAsDefaultProtocolClient('orca')"),
            "t.ts:1: name: takes the links of Orca",
        ),
        (
            "u.json",
            text("{\"author\": \"stablyai\"}"),
            "u.json:1: name: names the makers of Orca",
        ),
        (
            "v.ts",
            text("/* Copyright Stably */ const title = 'Orca'"),
            "v.ts:1: name: calls the app Orca",
        ),
        (
            "icon.png",
            b"\x89PNG\r\n\x1a\n\0".to_vec(),
            "icon.png: name: may be the logo of Orca",
        ),
        (
            "orca.gif",
            b"GIF89a\0".to_vec(),
            "orca.gif: name: may be the logo",
        ),
        (
            "orca.jpg",
            b"\xff\xd8\xff\0".to_vec(),
            "orca.jpg: name: may be the logo",
        ),
        ("o.ttf", b"\0\x01\0\0".to_vec(), "o.ttf: licence: is a font"),
        ("o.otf", b"OTTO\0".to_vec(), "o.otf: licence: is a font"),
        (
            "o.mpga",
            b"\xff\xfb\x90\0".to_vec(),
            "o.mpga: licence: is a sound",
        ),
        (
            "w.wav",
            b"RIFF\0\0\0\0WAVE".to_vec(),
            "w.wav: secret: is packed or built",
        ),
        (
            "favicon.ico",
            b"\0\0\x01\0".to_vec(),
            "favicon.ico: name: may be the logo",
        ),
        (
            "icon.icns",
            b"icns\0".to_vec(),
            "icon.icns: name: may be the logo",
        ),
        (
            "orca.webp",
            b"RIFF\0\0\0\0WEBP".to_vec(),
            "orca.webp: name: may be the logo",
        ),
        (
            "logo.svg",
            text("<svg/>"),
            "logo.svg: name: may be the logo of Orca",
        ),
    ];
    let mut missed = vec![];
    for (name, data, line) in &faults {
        put(tree.join(name), data);
        let out = refusal(&t, &all);
        if !out.contains(line) || out.contains(&token) {
            missed.push(format!("{line}\n  {out}"));
        }
        fs::remove_file(tree.join(name)).unwrap();
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));

    // A font passes with a text that names it, and only then.
    put(tree.join("n/Some-Font.ttf"), b"wOF2\0\0");
    put(tree.join("n/Other-OFL.txt"), "Other\nSIL OPEN FONT LICENSE");
    assert!(refusal(&t, &all).contains("n/Some-Font.ttf: licence"));
    put(tree.join("n/Some-OFL.txt"), "Some\nSIL OPEN FONT LICENSE");
    t.ok(&all);

    // Wide letters are no sound, and a copyright line has to name its holder.
    put(tree.join("wide.txt"), wide("one"));
    put(
        tree.join("own.ts"),
        "one\n\n// Copyright 2026 Stably, Invented Makers\n",
    );
    t.ok(&all);

    // A link is not followed, its target is read as text. The name of a file is read too, and not repeated.
    symlink("SYNTHETIC_99", tree.join("link")).unwrap();
    assert!(refusal(&t, &all).contains("link:1: private: holds a private word"));
    fs::remove_file(tree.join("link")).unwrap();
    put(tree.join("SYNTHETIC_99.md"), "clean");
    assert!(refusal(&t, &all).contains("[redacted]: private: stands in the name of the file"));
    fs::remove_file(tree.join("SYNTHETIC_99.md")).unwrap();

    let name = format!("AKIA{}.md", "SYNTHETIC0000099");
    put(tree.join(&name), "clean");
    assert!(refusal(&t, &all).contains("[redacted]: secret: stands in the name of the file"));
    fs::remove_file(tree.join(&name)).unwrap();

    fs::File::create(tree.join("large"))
        .unwrap()
        .set_len(17 << 20)
        .unwrap();
    assert!(refusal(&t, &all).contains("large: secret: is too large to look into"));
    // Nobody can look into it, so no entry helps, and least of all one for an empty file.
    let list = t.cwd.join("fork/reviewed.toml");
    put(&list, entry("large", "", "\"secret\""));
    assert!(refusal(&t, &all).contains("large: secret: is too large to look into"));
    fs::remove_file(&list).unwrap();
    fs::remove_file(tree.join("large")).unwrap();

    put(
        tree.join("LICENSE"),
        MIT.replace("Copyright (c) 2026 Invented Makers", ""),
    );
    assert!(refusal(&t, &all).contains("LICENSE: licence: the whole tree needs its MIT licence"));

    fs::remove_file(tree.join("LICENSE")).unwrap();
    assert!(refusal(&t, &all).contains("LICENSE: licence: the whole tree needs its MIT licence"));
}

#[test]
fn without_the_private_words_the_check_says_so_and_fails() {
    let (t, tree) = start();
    assert!(refusal(&t, &["fork", "check", "/nowhere"]).contains("/nowhere: "));
    let empty = t.root.join("empty");
    fs::create_dir(&empty).unwrap();
    let out = refusal(&t, &["fork", "check", empty.to_str().unwrap()]);
    assert!(out.contains("LICENSE: licence"), "{out}");
    fs::remove_file(t.root.join("patterns")).unwrap();
    let all = ["fork", "check", tree.to_str().unwrap()];
    assert!(refusal(&t, &all).contains("The list of private words is missing on this computer"));
    // The other rules still run.
    put(tree.join("a.txt"), token());
    let out = refusal(&t, &all);
    for line in ["a.txt:1: secret", "is missing", "1 secret in 6 files"] {
        assert!(out.contains(line), "{line} {out}");
    }
    // A list that others can read is no list.
    put(t.root.join("patterns"), "SYNTHETIC_99\n");
    mode(t.root.join("patterns"), 0o644);
    assert!(refusal(&t, &all).contains("private identifier patterns"));
}

#[test]
fn an_entry_lets_through_one_file_with_one_checksum_for_its_rules() {
    let (t, tree) = start();
    let list = t.cwd.join("fork/reviewed.toml");
    let all = ["fork", "check", tree.to_str().unwrap()];
    let data = format!("SYNTHETIC_99 {}\n", token());
    put(tree.join("a.txt"), &data);

    put(t.root.join(OWN), entry("a.txt", &data, "\"private\""));
    let out = refusal(&t, &all);
    assert!(
        out.contains("a.txt:1: secret") && !out.contains("private:"),
        "{out}"
    );
    put(&list, entry("a.txt", &data, "\"secret\""));
    t.ok(&all);
    put(tree.join("c.txt"), &data);
    put(tree.join("d.txt"), "SYNTHETIC_99");
    let out = refusal(&t, &all);
    assert!(out.contains("1 secret, 2 private in 8 files"), "{out}");
    fs::remove_file(tree.join("c.txt")).unwrap();
    fs::remove_file(tree.join("d.txt")).unwrap();
    // The same bytes at another place are another file.
    put(tree.join("b.txt"), &data);
    assert!(refusal(&t, &all).contains("b.txt:1: private"));
    fs::remove_file(tree.join("b.txt")).unwrap();

    put(tree.join("a.txt"), format!("{data}more\n"));
    let out = refusal(&t, &all);
    for line in [
        "a.txt:1: private",
        "a.txt:1: secret",
        "a.txt: reviewed: the file is another one",
    ] {
        assert!(out.contains(line), "{line} {out}");
    }
    fs::remove_file(tree.join("a.txt")).unwrap();
    assert!(refusal(&t, &all).contains("a.txt: reviewed: the file is gone"));
    fs::remove_file(t.root.join(OWN)).unwrap();

    let good = entry("a.txt", "", "\"name\"");
    for (text, why) in [
        (
            good.replace("a.txt", "src/../a.txt"),
            "needs a path inside the release",
        ),
        (
            good.replace("a.txt", "/a.txt"),
            "needs a path inside the release",
        ),
        (
            good.replace("a.txt", "src/"),
            "needs a path inside the release",
        ),
        (
            good.replace("sha256 = \"", "sha256 = \"A"),
            "needs a SHA-256 checksum",
        ),
        (good.replace("\"name\"", ""), "needs a rule"),
        (good.replace("\"name\"", "\"all\""), "fork/reviewed.toml:4:"),
        (
            good.replace("\"name\"", "\"reviewed\""),
            "fork/reviewed.toml:4:",
        ),
        (good.replace("Invented", " "), "needs a reason"),
        (
            good.clone() + &good,
            "entry 2 needs only one entry for a path",
        ),
        (good.clone() + "folder = \"src\"\n", "fork/reviewed.toml"),
    ] {
        put(&list, text);
        let out = refusal(&t, &all);
        assert!(out.contains(why), "{why} {out}");
    }
    fs::remove_file(&list).unwrap();
    symlink(t.root.join("patterns"), &list).unwrap();
    refusal(&t, &all);
}

#[test]
fn entries_for_private_words_stay_on_the_computer() {
    let (t, tree) = start();
    let (list, own) = (t.cwd.join("fork/reviewed.toml"), t.root.join(OWN));
    let all = ["fork", "check", tree.to_str().unwrap()];
    let both = |why: &str| {
        for args in [&all[..], &["quality", "--inventory"]] {
            let out = refusal(&t, args);
            assert!(out.contains(why), "{why} {out}");
            assert!(!out.contains("a.txt"), "{out}");
        }
    };
    put(tree.join("a.txt"), "SYNTHETIC_99");
    let good = entry("a.txt", "SYNTHETIC_99", "\"private\"");

    // The public list would tell which files match, so it refuses the rule, also beside another one.
    let why = "fork/reviewed.toml: an entry names the rule private";
    for text in [&good, &good.replace("\"private\"", "\"name\", \"private\"")] {
        put(&list, text);
        both(why);
    }
    // A good entry on the computer does not make up for it.
    put(&own, &good);
    both(why);
    fs::remove_file(&list).unwrap();
    t.ok(&all);

    // The other rules belong to the public list, because every computer has to agree on them.
    for rules in ["\"secret\"", "\"private\", \"secret\""] {
        put(&own, good.replace("\"private\"", rules));
        both("private-reviewed.toml: an entry may name only the rule private");
    }
    put(&own, good.replace("Invented", " "));
    both("private-reviewed.toml: entry 1 needs a reason");
    put(&own, &good);
    let unsafe_list = "private-reviewed.toml must be an owner-only file outside the repository";
    mode(&own, 0o640);
    both(unsafe_list);
    fs::remove_file(&own).unwrap();
    symlink(t.root.join("patterns"), &own).unwrap();
    both(unsafe_list);
    fs::remove_file(&own).unwrap();
    // Inside the repository the next commit could take it along, also when the words are missing there.
    put(t.cwd.join(OWN), &good);
    let mut cmd = t.cmd(&t.slop);
    cmd.env("SLOPMEISTER_PRIVATE_PATTERNS", t.cwd.join("patterns"));
    let out = cmd.args(all).output().unwrap();
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(
        !out.status.success() && text.contains(unsafe_list),
        "{text}"
    );

    // A missing list lets nothing through.
    assert!(refusal(&t, &all).contains("a.txt:1: private"));
    put(&own, &good);
    put(tree.join("a.txt"), "SYNTHETIC_99 more");
    let out = refusal(&t, &all);
    for line in [
        "a.txt:1: private",
        "a.txt: reviewed: the file is another one",
    ] {
        assert!(out.contains(line), "{line} {out}");
    }
}

#[test]
fn the_list_of_a_computer_does_not_disturb_a_checkout_without_the_release() {
    let (t, _) = start();
    let here = ["fork", "check"];
    let one = entry("a.txt", "SYNTHETIC_99", "\"private\"");
    put(t.root.join(OWN), &one);
    assert!(t.ok(&here).contains("no folder orca/ here"));

    // With the release there, an entry without its file is an error as before.
    fill(&t.cwd.join("orca"));
    t.git(&["add", "."]);
    let gone = "orca/a.txt: reviewed: the file is gone";
    assert!(refusal(&t, &here).contains(gone));

    // The public list comes with the release, so its entries count in each checkout.
    t.git(&["rm", "-rqf", "orca"]);
    put(
        t.cwd.join("fork/reviewed.toml"),
        one.replace("private", "name"),
    );
    assert!(refusal(&t, &here).contains(gone));
}

#[test]
fn a_branch_is_checked_in_all_that_it_brings_and_quality_agrees() {
    let (t, _) = start();
    let (check, quality) = (["fork", "check"], ["quality", "--inventory"]);
    let (orca, list) = (t.cwd.join("orca"), t.cwd.join("fork/reviewed.toml"));
    assert!(t.ok(&check).contains("no folder orca/ here"));
    let commit = |what: &str| {
        t.git(&["add", "-A"]);
        t.git(&["commit", "--allow-empty", "-qm", what]);
    };
    let land = || {
        t.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    };
    fill(&orca);
    commit("Bring the release in");
    t.ok(&check);

    // Each state of a fault is red in both, and green in both with one entry.
    let data = format!("SYNTHETIC_99 {}\n", token());
    let passes = entry("a.txt", &data, "\"secret\"");
    let (own, word) = (t.root.join(OWN), entry("a.txt", &data, "\"private\""));
    let both = |line: &str| {
        for args in [&check[..], &quality[..]] {
            let out = refusal(&t, args);
            assert!(out.contains(line), "{line} {out}");
        }
    };
    put(orca.join("a.txt"), &data);
    both("orca/a.txt:1");
    t.git(&["add", "-A"]);
    fs::remove_file(orca.join("a.txt")).unwrap();
    assert!(refusal(&t, &check).contains("orca/a.txt:1: private"));
    refusal(&t, &quality);
    put(orca.join("a.txt"), &data);
    put(&list, &passes);
    both(":1: private");
    put(&own, &word);
    t.ok(&check);
    t.ok(&quality);
    commit("Add a file that a person looked at");
    // Each file is read once, also when the list is new.
    let out = t.ok(&check);
    assert!(out.contains("nothing found in 6 files"), "{out}");
    t.ok(&quality);

    // An entry never lets a file of ours through, also not by the same path and bytes.
    put(t.cwd.join("a.txt"), &data);
    assert!(refusal(&t, &quality).contains("a.txt:1"));
    fs::remove_file(t.cwd.join("a.txt")).unwrap();
    // An entry for one rule leaves the other one closed in both.
    fs::remove_file(&own).unwrap();
    both(":1: private");
    put(&own, &word);
    put(&list, entry("a.txt", &data, "\"name\""));
    assert!(refusal(&t, &check).contains("orca/a.txt:1: secret"));
    assert!(refusal(&t, &quality).contains(":1: private identifier or secret"));
    put(&list, &passes);

    // What an older commit brought is public too. Only a name can be put right later.
    let other = data.replace("SYNTHETIC_99", "SYNTHETIC_99 again");
    put(orca.join("b.txt"), &other);
    put(orca.join("c.ts"), "const title = 'Orca'\n");
    commit("Bring two faults");
    assert!(refusal(&t, &check).contains("orca/c.ts:1: name"));
    let short = &t.git(&["rev-parse", "HEAD"])[..10];
    fs::remove_file(orca.join("b.txt")).unwrap();
    fs::remove_file(orca.join("c.ts")).unwrap();
    commit("Take them out");
    let out = refusal(&t, &check);
    assert!(
        out.contains(&format!("commit {short}: orca/b.txt:1: private")),
        "{out}"
    );
    assert!(!out.contains("c.ts"), "{out}");
    refusal(&t, &quality);

    // Files that came in before are not read again, but an entry that changes opens its file again.
    t.git(&["reset", "-q", "--hard", "HEAD~2"]);
    put(orca.join("d.ts"), "const title = 'Orca'\n");
    let title = entry("d.ts", "const title = 'Orca'\n", "\"name\"");
    put(&list, format!("{passes}{title}"));
    commit("Add a title that a person looked at");
    land();
    put(orca.join("src/app.ts"), "changed\n");
    assert!(t.ok(&check).contains("in 1 files"));
    put(&list, &passes);
    assert!(refusal(&t, &check).contains("orca/d.ts:1: name"));
    commit("Take the entry out");
    assert!(refusal(&t, &check).contains("orca/d.ts:1: name"));
    t.git(&["reset", "-q", "--hard", "HEAD~1"]);

    // The launcher leaves some files out of a workspace, and the index still has them.
    t.git(&["update-index", "--skip-worktree", "orca/a.txt"]);
    fs::remove_file(orca.join("a.txt")).unwrap();
    t.ok(&check);
    t.git(&["update-index", "--no-skip-worktree", "orca/a.txt"]);
    t.git(&["checkout", "-q", "--", "orca/a.txt"]);

    // Both read the target of a link, and let it through by its entry.
    symlink("SYNTHETIC_99", orca.join("link")).unwrap();
    both("private");
    let link = entry("link", "SYNTHETIC_99", "\"private\"");
    put(&own, format!("{word}{link}"));
    t.ok(&check);
    t.ok(&quality);
    t.git(&["add", "-A"]);
    t.ok(&check);
    t.ok(&quality);
    t.git(&["reset", "-q", "--hard"]);
    put(&own, &word);

    // Without the folder each entry is one too many.
    t.git(&["rm", "-qr", "orca"]);
    let out = refusal(&t, &check);
    assert!(
        out.contains("orca/a.txt: reviewed: the file is gone"),
        "{out}"
    );
    assert!(!out.contains("licence"), "{out}");
    t.git(&["reset", "-q", "--hard"]);

    // A file that is too large is named, and what comes after it is still read.
    let large = fs::File::create(orca.join("large")).unwrap();
    large.set_len(17 << 20).unwrap();
    put(orca.join("later.txt"), "SYNTHETIC_99");
    t.git(&["add", "-A"]);
    let out = refusal(&t, &check);
    for line in [
        "orca/large: secret: is too large",
        "orca/later.txt:1: private",
    ] {
        assert!(out.contains(line), "{line} {out}");
    }
    t.git(&["reset", "-q", "--hard"]);

    let module = format!("160000,{},orca/part", "1".repeat(40));
    t.git(&["update-index", "--add", "--cacheinfo", &module]);
    assert!(refusal(&t, &check).contains("a part of another repository"));
}

/// Three branches from before the release, where `one` and `two` each take it in and the candidate takes both.
/// Returns the commit that all of them start from.
fn merges(t: &Setup) -> String {
    let start = t.git(&["rev-parse", "HEAD"]);
    t.git(&["switch", "-q", "main"]);
    fill(&t.cwd.join("orca"));
    t.git(&["add", "-A"]);
    t.git(&["commit", "-qm", "Bring the release in"]);
    t.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for name in ["one", "two"] {
        t.git(&["switch", "-qc", name, &start]);
        // The same bytes as in the release, at a path of ours.
        put(t.cwd.join(name), MIT);
        t.git(&["add", "-A"]);
        t.git(&["commit", "-qm", name]);
        t.git(&["merge", "-q", "--no-edit", "main"]);
    }
    t.git(&["switch", "-q", "candidate"]);
    for name in ["one", "two"] {
        t.git(&["merge", "-q", "--no-ff", "--no-edit", name]);
    }
    start
}

#[test]
fn merges_that_bring_the_same_files_read_each_path_and_content_once() {
    let (t, _) = start();
    let start = merges(&t);
    let reads = t.root.join("reads");
    // Each ID is written down before Git gets it, because the program ends this script right after the last answer.
    let git = format!(
        "#!/bin/sh\ncase \"$*\" in *'cat-file --batch') while read -r id; do echo \"$id\" >> '{}'; echo \"$id\"; done | /usr/bin/git \"$@\"; exit;; esac\nexec /usr/bin/git \"$@\"\n",
        reads.display()
    );
    write_program(&t.root.join("tools/git"), git, 0o700);
    let all = t.git(&[
        "diff-tree",
        "-r",
        "--no-renames",
        "--no-abbrev",
        &start,
        "HEAD",
    ]);
    // Git is asked by the ID alone, so the same bytes at two paths stand there twice.
    let ids = |folder: &str| {
        let rows = all.lines().filter_map(|l| l.split_once('\t'));
        let rows = rows.filter(|(_, path)| path.starts_with(folder));
        let mut ids: Vec<_> = rows
            .map(|(row, _)| row.split(' ').nth(3).unwrap())
            .collect();
        ids.sort();
        ids.join("\n")
    };
    for (args, folder, count) in [
        (["quality", "--inventory"], "", 7),
        (["fork", "check"], "orca/", 5),
    ] {
        put(&reads, "");
        t.ok(&args);
        let asked = text(&reads);
        let mut asked: Vec<_> = asked.lines().collect();
        asked.sort();
        assert_eq!(asked.len(), count, "{args:?}");
        assert_eq!(asked.join("\n"), ids(folder), "{args:?}");
    }
}

#[test]
fn a_private_word_is_found_wherever_a_branch_with_merges_holds_it() {
    let (t, _) = start();
    merges(&t);
    let clean = t.git(&["rev-parse", "HEAD"]);
    let quality = ["quality", "--inventory"];
    t.ok(&quality);
    let commit = |files: &[&str], data: &str| {
        for file in files {
            put(t.cwd.join(file), data);
        }
        t.git(&["add", "-A"]);
        t.git(&["commit", "-qm", "Write"]);
    };
    let remove = |file: &str| {
        t.git(&["rm", "-q", file]);
        t.git(&["commit", "-qm", "Take it out"]);
    };
    // The finding names a commit that holds the file at this path.
    let found = |path: &str, line: usize| {
        let out = refusal(&t, &quality);
        let (short, rest) = out
            .split_once("commit:")
            .unwrap()
            .1
            .split_once(':')
            .unwrap();
        assert!(rest.starts_with(&format!("{line}: private")), "{out}");
        t.git(&["cat-file", "-e", &format!("{short}:{path}")]);
        t.git(&["reset", "-q", "--hard", &clean]);
    };
    let word = "fine\nSYNTHETIC_99\n";

    commit(&["word"], word);
    remove("word");
    found("word", 2);

    // Only one side of a merge holds it.
    t.git(&["switch", "-q", "two"]);
    commit(&["word"], word);
    remove("word");
    t.git(&["switch", "-q", "candidate"]);
    t.git(&["merge", "-q", "--no-ff", "--no-edit", "two"]);
    found("word", 2);

    // No side of the merge holds it, only the merge itself.
    let merge = |message: &str| {
        t.git(&["branch", "-qf", "side", "main"]);
        t.git(&["switch", "-q", "side"]);
        commit(&["side"], "side\n");
        t.git(&["switch", "-q", "candidate"]);
        t.git(&["merge", "-q", "--no-ff", "-m", message, "side"]);
    };
    merge("Join");
    put(t.cwd.join("word"), word);
    t.git(&["add", "-A"]);
    t.git(&["commit", "-q", "--amend", "--no-edit"]);
    remove("word");
    found("word", 2);
    merge("Join\n\nSYNTHETIC_99");
    let out = refusal(&t, &quality);
    let short = t.git(&["rev-parse", "--short", "HEAD"]);
    assert!(out.contains(&format!("commit:{short}:")), "{out}");
    t.git(&["reset", "-q", "--hard", &clean]);

    // The entry lets the file of the release through and says nothing about the same bytes at another path.
    put(t.root.join(OWN), entry("a.txt", word, "\"private\""));
    commit(&["orca/a.txt"], word);
    t.ok(&quality);
    t.git(&["reset", "-q", "--hard", &clean]);
    // In one commit Git names the file of the release first, so the other one comes when the bytes are known.
    commit(&["orca/a.txt", "z.txt"], word);
    remove("z.txt");
    found("z.txt", 2);
}
