//! The notes sync of `assets/home/drive/drive-sync.sh` after a stop, with the real rclone.
use super::{
    documents::{World, age, sweep, tree},
    *,
};

/// Stands before `cp` and `mv`, with which the script handles its listings, and cuts it off right
/// after the call that `CUT` names.
const COUNTED: &str = r#"#!/bin/bash
"/bin/${0##*/}" "$@" || exit
echo >> "$HOME/calls.listings"
if [ "${CUT-}" = "listings:$(wc -l < "$HOME/calls.listings"):KILL" ]; then
    : > "$HOME/cut"
    kill -KILL 0
fi
"#;

fn listings(world: &World) -> Vec<String> {
    let state = world.state().into_keys();
    state.filter(|name| name.ends_with(".lst")).collect()
}

#[test]
fn a_stopped_notes_sync_loses_nothing_and_brings_nothing_back() {
    let places = [
        "end",
        "Path2 checking",
        "Queue delete",
        "Do queued copies to",
        "Updating listings",
    ];
    sweep(|step| {
        let Some(place) = places.get((step - 1) / 2) else {
            return false;
        };
        let world = World::synced(true);
        world.edit();
        let out = world.sync(&["vault"], &format!("bisync:{place}:TERM"));
        assert!(world.path("cut").exists() && world.marked(), "{place}");
        // 141 is a broken pipe, so rclone could not end in order.
        assert_ne!(out.status.code(), Some(141), "{place}");
        assert!(!world.text("calls").contains("--recover"));
        let locked = world.state().keys().any(|name| name.ends_with(".lck"));
        if listings(&world).len() == 2 && !locked {
            world.spoil();
            world.settled(place);
            return true;
        }
        // rclone may also leave its lock or no listings. Then a person has to look.
        assert_ne!(place, &"end");
        let sides = || [tree(&world.path("docs")), tree(&world.path("drive"))];
        let before = sides();
        assert!(!world.sync(&["vault"], "").status.success(), "{place}");
        assert!(before == sides(), "{place}");
        true
    });
}

#[test]
fn a_killed_notes_sync_stands_still() {
    for place in ["Path2 checking", "Do queued copies to", "Updating listings"] {
        // The kill follows a line in the log. On a busy computer rclone can be done before it comes,
        // and then no run was killed. So the lock of the killed run has to be there.
        let killed = (0..5).find_map(|_| {
            let world = World::synced(true);
            world.edit();
            assert!(world.cut(&format!("bisync:{place}:KILL")), "{place}");
            let lock = world.state().into_keys().find(|n| n.ends_with(".lck"))?;
            Some((world, format!("state/{lock}")))
        });
        let (world, lock) =
            killed.unwrap_or_else(|| panic!("{place}: rclone was done before each of five kills"));
        let sides = || [tree(&world.path("docs")), tree(&world.path("drive"))];
        let before = sides();
        // First the lock of the dead run is still young, then it has expired.
        // In the first round the person acts at once, and that lock must not stop them.
        let rounds: &[bool] = match place {
            "Path2 checking" => &[false],
            _ => &[false, true, true],
        };
        for &expired in rounds {
            if expired && world.path(&lock).exists() {
                let mut text: serde_json::Value = serde_json::from_str(&world.text(&lock)).unwrap();
                text["TimeExpires"] = "2020-01-01T00:00:00Z".into();
                world.write(&lock, &text.to_string());
                age(&world.path(&lock), 200);
            }
            let out = world.sync(&["vault"], "");
            let told = String::from_utf8_lossy(&out.stderr).into_owned();
            // rclone itself stops, not a check before it.
            assert!(
                !out.status.success() && told.contains("Failed to bisync"),
                "{told}"
            );
            assert!(!world.text("calls").contains("--recover"));
            assert!(before == sides(), "{place}");
        }
        // A person moves the folder aside and syncs into an empty one.
        fs::rename(world.path("docs"), world.path("aside")).unwrap();
        for args in [&["vault", "--resync"][..], &["vault"]] {
            checked(world.sync(args, ""));
        }
        assert!(tree(&world.path("docs")) == tree(&world.path("drive")));
    }
}

#[test]
fn a_notes_sync_cut_off_while_it_puts_its_listings_back_does_it_again() {
    let steps = sweep(|step| {
        let world = World::synced(true);
        assert!(world.cut("bisync:end:TERM"));
        world.spoil();
        world.edit();
        for name in ["cp", "mv"] {
            let file = world.path(&format!("bin/{name}"));
            slop_testkit::api::write_program(&file, COUNTED, 0o700);
        }
        let cut = world.cut(&format!("listings:{step}:KILL"));
        world.settled(&format!("listings {step}"));
        cut
    });
    assert!(steps > 8, "{steps}");
}
