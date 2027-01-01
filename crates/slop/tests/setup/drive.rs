use super::*;

#[test]
fn doctor_names_a_drive_sync_of_another_version_and_leaves_it() {
    let mut t = minimal();
    t.release();
    let report = || {
        let mut cmd = t.cmd(&t.slop);
        cmd.arg("doctor").env("PATH", t.root.join("tools"));
        let text = t.run(cmd, "", "");
        let row = text.lines().find(|l| l.starts_with("drive-sync-files"));
        row.map(str::to_owned)
    };
    assert_eq!(report(), None);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/home");
    let units = t.home.join(".config/systemd/user");
    let script = t.home.join(".local/bin/slopmeister-drive-sync");
    fs::create_dir_all(&units).unwrap();
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    for name in ["drive-sync-documents.service", "drive-sync-documents.timer"] {
        fs::copy(assets.join("systemd").join(name), units.join(name)).unwrap();
    }
    fs::copy(assets.join("drive/drive-sync.sh"), &script).unwrap();
    assert_eq!(report().unwrap(), "drive-sync-files: ok");

    let timer = units.join("drive-sync-documents.timer");
    for file in [&script, &timer] {
        let edited = format!("{}# edited\n", text(file));
        put(file, &edited);
        let row = report().unwrap();
        assert!(row.starts_with("drive-sync-files: problem, "), "{row}");
        assert!(row.contains(file.file_name().unwrap().to_str().unwrap()));
        // The notes sync is not installed here, so nobody misses its units.
        assert!(!row.contains("drive-sync-vault"), "{row}");
        assert_eq!(text(file), edited);
    }
}
