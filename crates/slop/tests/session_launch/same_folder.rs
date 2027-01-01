use super::*;

/// The folders beside the repository that a fresh worker may write to, and its mark for the notes.
fn start(t: &World) -> (Vec<Value>, Value) {
    let reply = t.launch(&["--tool", "codex", "--model", "fixture-model"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let state = read(t.config(&t.ws).join("state.json"));
    let mut grants = state["grants"].as_array().unwrap().clone();
    grants.retain(|folder| *folder != json!(t.repo));
    (grants, state["mainframe"].clone())
}

#[test]
fn a_computer_in_use_gives_its_workers_the_folder_that_they_had() {
    let settings = ".config/slop/config.toml";
    let drive = |t: &World| {
        let folder = t.home.join("My Drive/notes");
        fs::create_dir_all(&folder).unwrap();
        folder.canonicalize().unwrap()
    };

    let t = World::new("slopmeister-variable");
    assert!(!t.home.join(settings).exists());
    assert_eq!(start(&t), (vec![json!(t.root.join("vault"))], Value::Null));

    let mut t = World::new("slopmeister-link");
    t.env.remove("SLOPMEISTER_VAULT");
    let folder = drive(&t);
    fs::create_dir_all(t.home.join(".slopmeister")).unwrap();
    symlink(&folder, t.home.join(".slopmeister/vault")).unwrap();
    assert_eq!(start(&t), (vec![json!(folder)], Value::Null));

    let t = World::new("slopmeister-differ");
    let text = format!("[paths]\ncellar = '{}'\n", drive(&t).display());
    put(t.home.join(settings), text);
    assert_eq!(start(&t), (vec![json!(t.root.join("vault"))], Value::Null));

    // The settings alone never opened a folder to a worker.
    let mut t = World::new("slopmeister-settings");
    t.env.remove("SLOPMEISTER_VAULT");
    let text = format!("[paths]\ncellar = '{}'\n", drive(&t).display());
    put(t.home.join(settings), text);
    assert_eq!(start(&t), (vec![], Value::Null));
}
