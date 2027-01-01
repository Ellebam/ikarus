use super::*;

const FRESH: [&str; 4] = ["--tool", "codex", "--model", "fixture-model"];

fn switch(t: &World, on: bool) {
    let text = format!("[features]\nmainframe = {on}\n");
    put(t.home.join(".config/slop/config.toml"), text);
}

/// The grants and the mark of the worker, and that its texts agree with them.
fn notes(t: &World) -> (Value, Value) {
    let state = read(t.config(&t.ws).join("state.json"));
    let vault = t.root.join("vault");
    let grants = &state["grants"];
    let on = grants == &json!([t.repo, vault]);
    assert!(on || grants == &json!([t.repo]), "{grants}");
    for file in ["AGENTS.md", ".codex/config.toml"] {
        let text = text(t.ws.join(file));
        assert_eq!(
            text.contains(path(&vault)),
            on && file != "AGENTS.md",
            "{file}"
        );
        // The line of the agreement is in the checksum that a start compares.
        let sum = slop_core::api::hex::sha256(text.as_bytes());
        assert_eq!(state["files"][file][0], sum, "{file}");
    }
    let rules = text(t.ws.join("AGENTS.md"));
    assert_eq!(rules.contains("Commit vault notes with"), on);
    assert_eq!(rules.contains("This session has no vault."), !on);
    (grants.clone(), state["mainframe"].clone())
}

fn again(t: &World) {
    let reply = t.launch(&[&FRESH[..], &["--redispatch"]].concat());
    assert_eq!(reply["ok"], true, "{reply}");
}

#[test]
fn a_worker_keeps_what_the_switch_said_at_its_start() {
    let off = World::new("slopmeister-off");
    switch(&off, false);
    let reply = off.launch(&FRESH);
    assert_eq!(reply["ok"], true, "{reply}");
    let none = (json!([off.repo]), json!(false));
    assert_eq!(notes(&off), none);
    switch(&off, true);
    again(&off);
    assert_eq!(notes(&off), none);

    let on = World::new("slopmeister-on");
    let reply = on.launch(&FRESH);
    assert_eq!(reply["ok"], true, "{reply}");
    // The record of a worker with notes is the same as before the switch.
    let all = (json!([on.repo, on.root.join("vault")]), Value::Null);
    assert_eq!(notes(&on), all);
    switch(&on, false);
    again(&on);
    assert_eq!(notes(&on), all);
}

#[test]
fn a_planet_without_notes_gives_its_workers_none() {
    let t = World::new("slopmeister-planet-off");
    let plot = PLOT.replacen("[target]\n", "[target]\nmainframe = false\n", 1);
    assert_ne!(plot, PLOT);
    put(
        t.home
            .join(".config/slop/overlay/plots/slopmeister/plot.toml"),
        plot,
    );
    let reply = t.launch(&FRESH);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(notes(&t), (json!([t.repo]), json!(false)));
}

#[test]
fn the_weekly_jobs_start_without_notes() {
    for role in ["--weekly-update", "--weekly-housekeeping"] {
        let mut t = World::new("slopmeister-weekly-off");
        t.env.insert("TEST_TOOL", "claude".into());
        private_dir(&t.root.join("claude/projects"));
        switch(&t, false);
        let reply = t.launch(&["--tool", "claude", "--model", "fixture-model", role]);
        assert_eq!(reply["ok"], true, "{role}: {reply}");
        let state = read(t.config(&t.ws).join("state.json"));
        assert_eq!(state["grants"], json!([t.repo]), "{role}");
        assert_eq!(state["mainframe"], false, "{role}");
        let vault = t.root.join("vault");
        for file in ["CLAUDE.md", ".claude/access-settings.json"] {
            assert!(
                !text(t.ws.join(file)).contains(path(&vault)),
                "{role}: {file}"
            );
        }
        assert!(text(t.ws.join("CLAUDE.md")).contains("This session has no vault."));
    }
}
