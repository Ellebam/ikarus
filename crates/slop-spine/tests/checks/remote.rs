use super::*;

fn tested() -> World {
    let w = World::new("");
    w.slop(&["candidate", "freeze"]);
    w.slop(&["spine", "gate"]);
    w
}

/// Changes what one Git command does, for example `fetch`. The rest runs the real Git.
fn hook(w: &World, command: &str, text: &str) {
    script(
        &w.home.join("bin/git"),
        &format!(
            "real=/usr/bin/git\nif test \"$1\" = {command}; then\n{text}\nfi\nexec $real \"$@\""
        ),
    );
}

#[test]
fn a_delivery_reads_only_the_refs_that_it_needs() {
    let w = tested();
    let main = w.git(&["rev-parse", "main"]);
    let mut refs = String::from("# pack-refs with: peeled fully-peeled sorted \n");
    refs += &format!("{main} refs/heads/main\n");
    for n in 1000..1300 {
        refs += &format!("{main} refs/heads/other-{n}\n");
    }
    fs::write(w.remote.join("packed-refs"), refs).unwrap();
    // The server keeps a copy of all that it answers to a read.
    let server = w.home.join("bin/upload");
    script(
        &server,
        r#"/usr/bin/git upload-pack "$@" | tee -a "$HOME/answers""#,
    );
    w.git(&[
        "config",
        "remote.origin.uploadpack",
        server.to_str().unwrap(),
    ]);
    assert_eq!(w.slop(DELIVER)["pushed"], true);
    let answers = fs::read(w.home.join("answers")).unwrap();
    let answers = String::from_utf8_lossy(&answers);
    for name in [
        "HEAD symref-target:refs/heads/main",
        " refs/heads/main",
        " refs/heads/feature",
    ] {
        assert!(answers.contains(name), "{name}");
    }
    assert_eq!(answers.matches("refs/heads/other-").count(), 0);
    // A read leaves no ref and no default branch here.
    assert_eq!(w.git(&["for-each-ref", "refs/remotes"]), "");
}

#[test]
fn an_old_git_reads_the_full_list() {
    let w = tested();
    hook(
        &w,
        "fetch",
        r#"for a in "$@"; do test "$a" != --no-auto-maintenance || exit 129; done"#,
    );
    assert_eq!(w.slop(DELIVER)["pushed"], true);
    assert_eq!(w.slop(DELIVER)["pushed"], false);
    w.git(&[
        "-C",
        w.remote.to_str().unwrap(),
        "symbolic-ref",
        "HEAD",
        "refs/heads/feature",
    ]);
    w.fails(DELIVER, "refusing main or default branch");
}

#[test]
fn a_branch_with_a_doubled_name_is_another_branch() {
    let w = tested();
    // Git takes such a branch for `refs/heads/feature` while that one is missing, also in a push.
    w.git(&[
        "push",
        "-q",
        "origin",
        "feature:refs/heads/refs/heads/feature",
    ]);
    w.fails(DELIVER, "the push did not arrive");
}

#[test]
fn a_hook_of_the_clone_cannot_change_the_default_branch() {
    let w = tested();
    let remote = w.remote.to_str().unwrap();
    w.git(&["-C", remote, "branch", "feature", "main"]);
    w.git(&["-C", remote, "symbolic-ref", "HEAD", "refs/heads/feature"]);
    let main = w.git(&["rev-parse", "main"]);
    // Newer Git, for example 2.53, starts this hook for a fetch, also in a dry run. Git 2.50 does not.
    script(
        &w.repo.join(".git/hooks/reference-transaction"),
        &format!(
            r#"touch "$HOME/hook"
echo "x fetch< {main} HEAD symref-target:refs/heads/main" > "${{GIT_TRACE_PACKET:-/dev/null}}""#
        ),
    );
    w.git(&["update-ref", "refs/heads/other", "main"]);
    fs::remove_file(w.home.join("hook")).unwrap();
    w.fails(DELIVER, "refusing main or default branch");
    assert!(!w.home.join("hook").exists());
}

#[test]
fn a_failed_read_is_no_missing_branch() {
    let w = tested();
    hook(
        &w,
        "fetch",
        r#"case "$*" in *refs/heads/feature*) echo "fatal: couldn't find remote" >&2; exit 128 ;; esac"#,
    );
    w.fails(DELIVER, "git failed (128): git fetch");
    w.absent();
}

#[test]
fn an_unclear_push_tells_what_the_server_has() {
    // Each case: what the push does, how many reads after it fail, and the answer.
    for (push, broken, answer) in [
        ("$real \"$@\"; exit 1", 0, Ok(())),
        ("$real \"$@\"", 1, Ok(())),
        ("exit 1", 0, Err("the push did not arrive")),
        ("exit 0", 0, Err("the push did not arrive")),
        (
            "$real \"$@\"; exit 1",
            2,
            Err("it is unknown if the push arrived"),
        ),
    ] {
        let w = tested();
        hook(
            &w,
            "fetch",
            &format!(
                r#"if test -f "$HOME/pushed" && test "$(wc -l < "$HOME/pushed")" -le {broken}; then
echo read >> "$HOME/pushed"; exit 128; fi"#
            ),
        );
        let bin = w.home.join("bin/git");
        let text = fs::read_to_string(&bin).unwrap();
        let push = format!(
            "if test \"$1\" = push; then\necho push > \"$HOME/pushed\"\n{push}\nexit 0\nfi\nexec "
        );
        script(
            &bin,
            &text
                .replace("#!/bin/sh\nset -eu\n", "")
                .replace("exec ", &push),
        );
        match answer {
            Ok(()) => assert_eq!(w.slop(DELIVER)["pushed"], true, "{push}"),
            Err(why) => w.fails(DELIVER, why),
        }
        if answer == Err("the push did not arrive") {
            w.absent();
        }
    }
}

#[test]
fn a_failed_push_is_not_hidden_by_an_older_commit_of_the_branch() {
    let w = tested();
    let remote = w.remote.to_str().unwrap();
    w.git(&["-C", remote, "branch", "feature", "main"]);
    hook(&w, "push", "echo refused >&2; exit 1");
    w.fails(DELIVER, "the push did not arrive");
    script(&w.home.join("bin/git"), "exec /usr/bin/git \"$@\"");
    assert_eq!(w.slop(DELIVER)["pushed"], true);
}

#[test]
fn a_branch_that_the_server_names_counts_without_its_files() {
    let w = tested();
    let remote = w.remote.to_str().unwrap();
    // The server has another commit there and cannot send one of its files.
    w.git(&["-C", remote, "branch", "feature", "main"]);
    let lost = w.repo.join("lost");
    fs::write(&lost, "lost").unwrap();
    let blob = w.git(&["-C", remote, "hash-object", "-w", lost.to_str().unwrap()]);
    fs::remove_file(&lost).unwrap();
    w.git(&["-C", remote, "read-tree", "main"]);
    let entry = format!("100644,{blob},lost");
    w.git(&["-C", remote, "update-index", "--add", "--cacheinfo", &entry]);
    let tree = w.git(&["-C", remote, "write-tree"]);
    let other = w.git(&["-C", remote, "commit-tree", "-m", "x", "-p", "main", &tree]);
    w.git(&["-C", remote, "update-ref", "refs/heads/feature", &other]);
    fs::remove_file(w.remote.join("objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    w.fails(DELIVER, "the push did not arrive");
    assert_eq!(w.git(&["-C", remote, "rev-parse", "feature"]), other);
}
