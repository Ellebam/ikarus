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

/// Starts the worker again in its workspace, as after a full context.
fn again(t: &World) -> Value {
    t.launch(&[
        "--tool",
        "codex",
        "--model",
        "fixture-model",
        "--redispatch",
    ])
}

/// The set-up makes the folder while a worker runs that started without one.
#[test]
fn a_worker_from_before_the_notes_goes_on_without_them() {
    let mut t = World::new("slopmeister-earlier");
    t.env.remove("SLOPMEISTER_VAULT");
    assert_eq!(start(&t), (vec![], Value::Null));
    fs::create_dir_all(t.home.join(".slopmeister/vault")).unwrap();
    let reply = again(&t);
    assert_eq!(reply["ok"], true, "{reply}");
    let state = read(t.config(&t.ws).join("state.json"));
    assert_eq!(state["grants"], json!([t.repo]));
}

/// The rights of a worker stay as they were at its start, so the answer names what happened.
#[test]
fn a_worker_from_before_a_move_is_told_that_the_notes_moved() {
    let mut t = World::new("slopmeister-moved");
    t.env.remove("SLOPMEISTER_VAULT");
    let [old, new] = ["old", "new"].map(|name| {
        let folder = t.home.join(name);
        fs::create_dir(&folder).unwrap();
        folder.canonicalize().unwrap()
    });
    let link = t.home.join(".slopmeister/vault");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    symlink(&old, &link).unwrap();
    assert_eq!(start(&t), (vec![json!(old)], Value::Null));
    fs::remove_file(&link).unwrap();
    symlink(&new, &link).unwrap();
    let error = again(&t).to_string();
    assert!(
        error.contains("the notes of this computer moved"),
        "{error}"
    );
    let way = "Save its notes, end it and start a new worker with the same task.";
    assert!(
        error.contains(way) && !error.contains("SLOPMEISTER_VAULT"),
        "{error}"
    );
}
