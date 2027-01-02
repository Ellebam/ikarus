use super::*;

const FRESH: [&str; 4] = ["--tool", "codex", "--model", "fixture-model"];
const NONE: &str = "This computer has no bots.";
const REPORT: &str = "the done report once to `bot:Dispatcher`.";

fn switch(t: &World, on: bool) {
    let text = format!("[features]\nbots = {on}\n");
    put(t.home.join(".config/slop/config.toml"), text);
}

/// Whether the worker was told that there are no bots. Its mark, text and checksum have to agree.
fn told(t: &World) -> bool {
    let state = read(t.config(&t.ws).join("state.json"));
    let rules = text(t.ws.join("AGENTS.md"));
    let none = state["bots"] == false;
    assert!(none || state["bots"].is_null(), "{state}");
    assert_eq!(rules.contains(NONE), none);
    assert_eq!(rules.contains(REPORT), !none);
    let sum = slop_core::api::hex::sha256(rules.as_bytes());
    assert_eq!(state["files"]["AGENTS.md"][0], sum);
    none
}

fn start(t: &World, more: &[&str]) {
    let reply = t.launch(&[&FRESH[..], more].concat());
    assert_eq!(reply["ok"], true, "{reply}");
}

#[test]
fn a_worker_on_a_computer_without_bots_is_sent_to_none() {
    let t = World::new("slopmeister-no-bots");
    switch(&t, false);
    start(&t, &[]);
    assert!(told(&t));
    // A restart keeps the text of the start.
    switch(&t, true);
    start(&t, &["--redispatch"]);
    assert!(told(&t));
}

#[test]
fn a_computer_without_the_line_keeps_its_text() {
    let t = World::new("slopmeister-with-bots");
    start(&t, &[]);
    assert!(!told(&t));
    switch(&t, false);
    start(&t, &["--redispatch"]);
    assert!(!told(&t));
}

/// Who launches with a manager has one, whatever the line says.
#[test]
fn a_worker_with_a_manager_keeps_the_way_to_it() {
    let name = "slopmeister-managed";
    let mut t = World::new(name);
    let (bot, _guard) = manager(&mut t);
    t.env.insert("TEST_TOOL", "codex".into());
    switch(&t, false);
    let launch = ["launch", path(&t.repo), "slopmeister", name];
    let more = ["--managed-by", "bot:sample", "--confirm-timeout", "3"];
    t.ok(&bot, &[&launch[..], &FRESH, &more].concat());
    assert!(!told(&t));
}

/// So the text for a computer without bots can never stand beside a manager.
#[test]
fn a_worker_without_a_manager_gets_none_later() {
    let name = "slopmeister-unmanaged";
    let mut t = World::new(name);
    switch(&t, false);
    start(&t, &[]);
    let (bot, _guard) = manager(&mut t);
    switch(&t, true);
    let launch = ["launch", path(&t.repo), "slopmeister", name];
    let by = ["--managed-by", "bot:sample", "--confirm-timeout", "3"];
    for action in [
        &["--redispatch"][..],
        &["--redispatch", "--take-over"],
        &["--redispatch", "--upgrade"],
        &["--reload"],
        &["--confirm"],
    ] {
        let reply = t.reply(&bot, &[&launch[..], &by, action].concat());
        assert_eq!(reply["error"], "manager mismatch", "{action:?} {reply}");
        let state = read(t.config(&t.ws).join("state.json"));
        assert!(state["manager_run"].as_str().unwrap_or_default().is_empty());
        assert!(told(&t));
    }
}
