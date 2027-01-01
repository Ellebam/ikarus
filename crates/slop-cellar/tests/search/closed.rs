use super::*;

/// The word stands in the text, the title, the heading and the name of closed notes only.
const WORD: &str = "zanzibar";

fn vault() -> Home {
    let h = Home::new();
    for field in ["pond", "both", "unlisted", "kitchen"] {
        let text = format!("---\nupdated: '2026-12-01'\n---\n# {WORD} {field}\n\n{WORD} lantern\n");
        h.note(&format!("fields/{field}/{WORD}.md"), &text);
    }
    h.note("fields/garden/own.md", "one lantern");
    h.note("knowledge/shared.md", "two lantern");
    h
}

fn silent(a: &Answer) {
    let all = a.all().to_lowercase();
    for word in [WORD, "pond", "unlisted", "both"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
}

#[test]
fn a_closed_note_is_found_only_from_its_own_planet() {
    let h = vault();
    let own = h.ask(&h.workspace("pond"), &[WORD]);
    assert_eq!(own.notes(), ["fields/pond/zanzibar"]);

    let garden = h.workspace("garden");
    let none = h.ask(&garden, &["nothing-at-all"]);
    let closed = h.ask(&garden, &[WORD]);
    // The same answer as for a word that stands nowhere, so not even the number of hits tells.
    assert_eq!(
        (closed.code, &closed.out, &closed.err),
        (none.code, &none.out, &none.err)
    );
    let both = h.ask(&garden, &["lantern"]);
    assert_eq!(both.notes(), ["fields/garden/own", "knowledge/shared"]);
    silent(&both);
}

#[test]
fn an_own_field_needs_its_name_and_every_other_one_is_refused_alike() {
    let h = vault();
    let garden = h.workspace("garden");
    let kitchen = h.ask(&garden, &["--field", "kitchen", WORD]);
    assert_eq!(kitchen.notes(), ["fields/kitchen/zanzibar"]);
    assert_eq!(h.ask(&garden, &[WORD]).notes(), [""; 0]);
    assert_eq!(
        h.ask(&garden, &["--field", "garden", "lantern"]).notes(),
        ["fields/garden/own", "knowledge/shared"]
    );
    let refused = h.ask(&garden, &["--field", "missing", WORD]);
    assert_eq!((refused.code, refused.out.as_str()), (1, ""));
    for name in [
        "pond",
        "Pond",
        "both",
        "unlisted",
        "../pond",
        "kitchen/../pond",
        "",
        ".",
        "_INDEX.md",
    ] {
        let a = h.ask(&garden, &["--field", name, WORD]);
        assert_eq!(
            (a.code, &a.out, &a.err),
            (1, &refused.out, &refused.err),
            "{name}"
        );
    }
    let twice = h.ask(&garden, &["--field", "kitchen", "--field", "pond", WORD]);
    assert_eq!((twice.code, twice.out.as_str()), (2, ""));
    silent(&twice);
    // A closed planet may name the same fields and no other closed one.
    let pond = h.workspace("pond");
    assert_eq!(h.ask(&pond, &["--field", "kitchen", WORD]).notes().len(), 2);
    assert_eq!(h.ask(&pond, &["--field", "both", WORD]).err, refused.err);
}

#[test]
fn without_a_readable_index_note_every_other_field_is_closed() {
    let h = vault();
    let garden = h.workspace("garden");
    let index = h.root().join("fields/_INDEX.md");
    let real = h.path.join("index.md");
    fs::rename(&index, &real).unwrap();
    let asked = || {
        let a = h.ask(&garden, &["--field", "kitchen", WORD]);
        assert_eq!((a.code, a.out.as_str()), (1, ""));
        let own = h.ask(&garden, &["lantern"]);
        assert_eq!(own.notes(), ["fields/garden/own", "knowledge/shared"]);
    };
    asked();
    symlink(&real, &index).unwrap();
    asked();
    fs::remove_file(&index).unwrap();
    fs::write(&index, b"## Own projects\n| K | kitchen | \xff |\n").unwrap();
    asked();
    fs::write(&index, INDEX).unwrap();
    assert_eq!(h.ask(&garden, &["--field", "kitchen", WORD]).code, 0);
    // A field that closes later is closed at the next question.
    fs::write(&index, INDEX.replace("| pond |", "| kitchen |")).unwrap();
    asked();
}

#[test]
fn only_the_workspace_says_which_planet_asks() {
    let h = vault();
    let pond = h.workspace("pond");
    let garden = h.workspace("garden");
    let run = |cwd: &Path, more: &[(&str, &Path)]| {
        let mut c = h.call(cwd, &[WORD]);
        c.envs(more.iter().copied());
        h.answer(c.output().unwrap())
    };
    let config = pond.join(".slopmeister-config");
    let claims = [
        ("PWD", &*pond),
        ("GIT_DIR", &config),
        ("GIT_WORK_TREE", &pond),
        ("SLOPMEISTER_PLOT", Path::new("pond")),
        ("SLOP_PLOT", Path::new("pond")),
        ("SLOP_WORKSPACE", &pond),
    ];
    let a = run(&garden, &claims);
    assert_eq!(a.notes(), [""; 0]);
    silent(&a);

    // A folder below the workspace belongs to it.
    let deep = pond.join("a/b");
    fs::create_dir_all(&deep).unwrap();
    assert_eq!(run(&deep, &[]).notes(), ["fields/pond/zanzibar"]);

    // A worktree of Git keeps its record behind the pointer.
    let (tree, git) = (
        h.path.join("work/tree"),
        h.path.join("main/.git/worktrees/tree"),
    );
    h.record(&tree, &git.join("slopmeister-config"), "pond");
    fs::write(tree.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    assert_eq!(run(&tree, &[]).notes(), ["fields/pond/zanzibar"]);

    // The main folder of a repository keeps it inside `.git`.
    let main = h.path.join("work/main");
    h.record(&main, &main.join(".git/slopmeister-config"), "pond");
    assert_eq!(run(&main, &[]).notes(), ["fields/pond/zanzibar"]);

    // Somebody else's record, a copied one and a loose one give no planet.
    let shared = |ws: &Path| {
        let a = run(ws, &[]);
        assert_eq!((a.code, a.notes()), (0, vec![]), "{ws:?}");
        silent(&a);
        let a = h.ask(ws, &["lantern"]);
        assert_eq!(a.notes(), ["knowledge/shared"], "{ws:?}");
        assert!(a.out.contains("only the shared notes"), "{}", a.out);
    };
    let thief = h.path.join("work/thief");
    fs::create_dir_all(&thief).unwrap();
    fs::write(thief.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    shared(&thief);
    let copy = h.path.join("work/copy/.slopmeister-config");
    fs::create_dir_all(&copy).unwrap();
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o700)).unwrap();
    fs::copy(config.join("state.json"), copy.join("state.json")).unwrap();
    shared(copy.parent().unwrap());
    // A repository inside the workspace is another place.
    let inner = pond.join("clone");
    fs::create_dir_all(inner.join(".git")).unwrap();
    shared(&inner);
    // Others could have put the record there or changed it.
    fs::set_permissions(&config, fs::Permissions::from_mode(0o770)).unwrap();
    shared(&pond);
    fs::set_permissions(&config, fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(config.join("state.json"), fs::Permissions::from_mode(0o644)).unwrap();
    shared(&pond);
}

#[test]
fn without_a_planet_only_the_shared_notes_are_searched() {
    let h = vault();
    let a = h.ask(&h.path, &["lantern"]);
    assert_eq!((a.code, a.notes()), (0, vec!["knowledge/shared"]));
    assert!(
        a.out.ends_with(
            "only the shared notes were searched, because this folder belongs to no planet\n"
        ),
        "{:?}",
        a.out
    );
    silent(&a);
    let named = h.ask(&h.path, &["--field", "kitchen", WORD]);
    assert_eq!((named.code, named.out.as_str()), (1, ""));
}

#[test]
fn a_place_inside_the_notes_or_a_heading_below_opens_nothing() {
    let h = vault();
    let garden = h.workspace("garden");
    // Seen from inside a closed field, its own folder would look like a shared one.
    h.note("fields/pond/knowledge/deep.md", WORD);
    let mut c = h.call(&garden, &[WORD]);
    c.env("SLOP_CELLAR", h.root().join("fields/pond"));
    let a = h.answer(c.output().unwrap());
    assert_eq!((a.code, a.out.as_str()), (1, ""));
    assert!(
        !a.err.contains(WORD) && !a.err.contains("deep"),
        "{}",
        a.err
    );
    // Also without the field list.
    fs::remove_file(h.root().join("fields/_INDEX.md")).unwrap();
    let mut c = h.call(&garden, &[WORD]);
    c.env("SLOP_CELLAR", h.root().join("fields/pond"));
    let a = h.answer(c.output().unwrap());
    assert_eq!((a.code, a.out.as_str()), (1, ""));
}

#[test]
fn a_place_inside_the_notes_is_refused_alike_whether_it_exists_or_not() {
    let h = vault();
    let garden = h.workspace("garden");
    let asked = |place: &str| {
        let mut c = h.call(&garden, &[WORD]);
        c.env("SLOP_CELLAR", h.root().join(place));
        // Removing the copy of an older version must not tell it either.
        notes::old_copy(&h.state());
        let a = h.answer(c.output().unwrap());
        assert_eq!((a.code, a.out.as_str()), (1, ""), "{place}");
        // What is left of it would tell, so a refused question removes nothing.
        assert!(h.state().join("shared.json").exists(), "{place}");
        a.err
    };
    let refusal = asked("fields/pond/zanzibar.md");
    // Links in a closed field to other notes and a folder that nobody can look into.
    let other = h.path.join("other");
    fs::create_dir_all(other.join("knowledge")).unwrap();
    fs::write(other.join("knowledge/a.md"), WORD).unwrap();
    symlink(&other, h.root().join("fields/pond/link")).unwrap();
    let locked = h.root().join("fields/pond/locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    for place in [
        "fields/pond/link",
        "fields/pond/link/.",
        "fields/pond/locked/x",
        "fields/pond/../..",
        "fields/missing/../..",
        "fields/pond/missing.md",
        "fields/pond/zanzibar.md/x",
        "fields/missing/x",
        "fields/pond",
    ] {
        assert_eq!(asked(place), refusal, "{place}");
    }
    // The configured place counts also when nothing in it has the look of notes.
    h.note("fields/pond/knowledge/deep.md", WORD);
    fs::remove_file(h.root().join("fields/_INDEX.md")).unwrap();
    fs::remove_dir_all(h.root().join("knowledge")).unwrap();
    assert_eq!(asked("fields/pond"), refusal);
}

#[test]
fn a_field_list_that_leaves_a_doubt_opens_nothing() {
    let h = vault();
    let garden = h.workspace("garden");
    let asked = |text: &str| {
        h.note("fields/_INDEX.md", text);
        h.ask(&garden, &["--field", "unlisted", WORD]).code
    };
    let row = "| New | unlisted | CONTEXT.md |\n";
    let list = |more: &str| asked(&INDEX.replace("\n## Archived", &format!("{more}\n## Archived")));
    assert_eq!(list(row), 0);
    // A placeholder in a sentence is harmless.
    assert_eq!(list(&format!("{row}\nSee `plots/<name>/`.\n")), 0);
    for more in [
        // Another list below the same heading.
        &format!("### Left\n\n{row}"),
        &format!("\nNo longer ours.\n\n{row}"),
        // In another column or another shape of a table.
        &format!("{row}\n## Left\n\n| unlisted | New | 2025 |\n"),
        &format!("{row}\n## Left\n\n | New | unlisted | 2025 |\n"),
        &format!("{row}\n## Left\n\nNew | unlisted | 2025\n"),
        &format!("{row}\n## Left\n\n| New | **unlisted** | 2025 |\n"),
        &format!("{row}\n## Left\n\n| New | [[fields/unlisted/CONTEXT\\|`x`]] |\n"),
        &format!("{row}\n## Left\n\n| New | un\\listed | 2025 |\n"),
        // An example or a remark is no list.
        &format!("{row}\n```\n## Left\n```\n"),
        &format!("{row}\n<!-- to be sorted -->\n"),
        &format!("{row}\n%% to be sorted %%\n"),
        &format!("{row}\n<pre>\n"),
        &format!("{row}\n> ```\n> text\n> ```\n"),
    ] {
        assert_eq!(list(more), 1, "{more}");
    }
    let head = "| Field | ID | Start here |\n|---|----|---|\n";
    for heading in [
        "## Own projects (archived)",
        "### Own projects",
        "## own projects",
        "Own projects",
    ] {
        assert_eq!(asked(&format!("{heading}\n\n{head}{row}")), 1, "{heading}");
    }
    let twice = format!("## Own projects\n\n## Own projects\n\n{head}{row}");
    assert_eq!(asked(&twice), 1);
    // Rows without the head of a table, and an ID in the head.
    for table in [
        row,
        &format!("| Field | ID | Start here |\n{row}"),
        &format!("| Field | ID | Start here |\n| a | b | c |\n{row}"),
        "| New | unlisted | CONTEXT.md |\n|---|----|---|\n",
        &format!("| Field | ID | Start here |\n|---|\n{row}"),
        &format!("| | | |\n|---|----|---|\n{row}"),
        "| Field | ID | Start here\n|---|----|---\n| New | unlisted | CONTEXT.md\n",
        "| Field | ID | Start here |\n|---|----|---|\n| New | unlisted | CONTEXT.md | x\n",
        &format!("| Field | ID | Start here |\n|---|:|---|\n{row}"),
    ] {
        assert_eq!(asked(&format!("## Own projects\n\n{table}")), 1, "{table}");
    }
    assert_eq!(asked(&format!("## Own projects\n\n{head}{row}")), 0);
}

#[test]
fn links_copies_and_unreadable_notes_say_nothing_about_closed_ones() {
    let h = vault();
    let garden = h.workspace("garden");
    let root = h.root();
    symlink(root.join("fields/pond"), root.join("knowledge/way")).unwrap();
    symlink(
        root.join("fields/pond/zanzibar.md"),
        root.join("knowledge/note.md"),
    )
    .unwrap();
    // The other commands warn about such a copy and name it.
    h.note("fields/pond/zanzibar.sync-conflict-1.md", WORD);
    h.note("fields/garden/_archived/zanzibar.md", WORD);
    h.note("_system/retros/zanzibar.md", WORD);
    h.note("fields/garden/.hidden/zanzibar.md", WORD);
    fs::write(root.join("fields/pond/zanzibar2.md"), b"\xff").unwrap();
    fs::set_permissions(root.join("fields/pond"), fs::Permissions::from_mode(0o000)).unwrap();
    let a = h.ask(&garden, &[WORD]);
    fs::set_permissions(root.join("fields/pond"), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!((a.code, a.notes(), a.err.as_str()), (0, vec![], ""));
    silent(&a);
    // An open note that cannot be read is named as a number, so that nobody trusts a silent gap.
    fs::write(root.join("knowledge/broken.md"), b"lantern \xff").unwrap();
    let a = h.ask(&garden, &["lantern"]);
    assert_eq!(a.notes(), ["fields/garden/own", "knowledge/shared"]);
    assert!(
        a.err.contains("1 note or folder could not be read"),
        "{}",
        a.err
    );
    let shut = root.join("knowledge/shut");
    fs::create_dir(&shut).unwrap();
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    let a = h.ask(&garden, &["lantern"]);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(a.err.contains("2 notes or folders"), "{}", a.err);
}
