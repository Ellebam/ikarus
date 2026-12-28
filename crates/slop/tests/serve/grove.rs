use super::*;
use std::process::{Output, Stdio};
use std::time::UNIX_EPOCH;

const HOST: &str = "grove.example.ts.net:8443";
const PAGE: &str = "<!doctype html><title>Test</title>";

fn invoke(cmd: &mut Command, code: i32) -> Output {
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    out
}
fn url(cmd: &mut Command) -> String {
    let url = String::from_utf8(invoke(cmd, 0).stdout)
        .unwrap()
        .trim()
        .to_owned();
    assert!(url.starts_with(&format!("https://{HOST}/")));
    url
}
fn settings(home: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let pages = home.join("pages");
    fs::create_dir(&pages).unwrap();
    fs::set_permissions(&pages, fs::Permissions::from_mode(0o2750)).unwrap();
    let config = home.join("config/grove.json");
    save(
        &config,
        &json!({"directory":pages,"base_url":format!("https://{HOST}")}),
    )
    .unwrap();
    (pages, config)
}
fn serve(sandbox: &Sandbox, name: &str, config: &Path) -> (Server, u16) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let server = Server(
        sandbox
            .command(SLOP)
            .args(["serve", name, "--config"])
            .arg(config)
            .arg("--port")
            .arg(port.to_string())
            .spawn()
            .unwrap(),
    );
    (server, port)
}
#[test]
fn publish_cleanup_and_view() {
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let home = &sandbox.home().canonicalize().unwrap();
    let (pages, config) = settings(home);
    let alias = home.join("bin/grove");
    symlink(SLOP, &alias).unwrap();
    let input = home.join("input");
    fs::write(&input, PAGE).unwrap();
    let command = |cleanup: bool| {
        let mut cmd = if cleanup {
            sandbox.command(SLOP)
        } else {
            sandbox.command(&alias)
        };
        if cleanup {
            cmd.args(["bloom", "cleanup"]);
        } else {
            cmd.arg("receive");
        }
        cmd.arg("--config")
            .arg(&config)
            .stdin(Stdio::from(fs::File::open(&input).unwrap()));
        cmd
    };
    let receipt = url(&mut command(false));
    let page = pages.join(receipt.rsplit('/').next().unwrap());
    assert_eq!(fs::read_to_string(&page).unwrap(), PAGE);
    assert_eq!(page.metadata().unwrap().mode() & 0o777, 0o640);
    assert_eq!(
        page.metadata().unwrap().gid(),
        pages.metadata().unwrap().gid()
    );
    assert_eq!(
        pages.join(".lock").metadata().unwrap().mode() & 0o777,
        0o600
    );
    fs::File::open(&page)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1))
        .unwrap();
    let unknown = pages.join("unknown");
    fs::write(&unknown, "").unwrap();
    for cleanup in [true, false] {
        let out = invoke(&mut command(cleanup), 65);
        assert!(String::from_utf8_lossy(&out.stderr).contains("GROVE_UNEXPECTED_ENTRY"));
        assert!(page.exists() && unknown.exists());
    }
    fs::remove_file(unknown).unwrap();
    invoke(&mut command(true), 0);
    assert!(!page.exists());
    let large = pages.join(format!("{}.html", "0".repeat(32)));
    let file = fs::File::create(&large).unwrap();
    file.set_len(1024 * 1024 * 1024).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(2200000000))
        .unwrap();
    let work = home.join("work");
    invoke(
        sandbox
            .command("/usr/bin/git")
            .args(["init", "-q"])
            .arg(&work),
        0,
    );
    let source = work.join("bloom-test.html");
    fs::write(&source, PAGE).unwrap();
    let publish = |cfg: &Path| {
        let mut cmd = sandbox.command(SLOP);
        cmd.env("HOME", home)
            .env("PATH", "/usr/bin:/bin")
            .args(["bloom", "publish", "--worktree"])
            .arg(&work)
            .arg("--config")
            .arg(cfg)
            .arg("--page")
            .arg(&source);
        cmd
    };
    let refuse = || {
        let out = invoke(&mut publish(&config), 1);
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("source"),
            "{out:?}"
        );
    };
    refuse();
    fs::write(work.join(".gitignore"), "bloom-*.html\n").unwrap();
    let link = home.join("other");
    fs::hard_link(&source, &link).unwrap();
    refuse();
    fs::remove_file(link).unwrap();
    let published = url(&mut publish(&config));
    assert!(!large.exists());

    let ssh = home.join(".ssh");
    fs::create_dir(&ssh).unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(ssh.join("slopmeister-remote.conf"), "Host test\n").unwrap();
    fs::set_permissions(
        ssh.join("slopmeister-remote.conf"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let remote = home.join("config/remote.json");
    save(
        &remote,
        &json!({"host":"test","base_url":format!("https://{HOST}")}),
    )
    .unwrap();
    let tools = home.join("mock");
    fs::create_dir(&tools).unwrap();
    let stub = tools.join("ssh");
    slop_testkit::api::write_program(
        &stub,
        r#"#!/bin/sh
case "$*" in *"-- test /bin/zsh -lc '/usr/local/bin/grove receive'") ;; *) exit 2 ;; esac
cat > sent
cat receipt
"#,
        0o700,
    );
    symlink("/usr/bin/git", tools.join("git")).unwrap();
    symlink("/bin/cat", tools.join("cat")).unwrap();
    for (receipt, expected) in [
        (published.as_str(), published.as_str()),
        ("https://other.invalid/bad", source.to_str().unwrap()),
    ] {
        fs::write(home.join("receipt"), receipt).unwrap();
        let out = invoke(publish(&remote).env("PATH", &tools), 0);
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), expected);
        assert_eq!(fs::read_to_string(home.join("sent")).unwrap(), PAGE);
    }
    // Installed units call the old name.
    for name in ["holodeck", "grove"] {
        view(&sandbox, name, &config, &published);
    }
}

fn view(sandbox: &Sandbox, name: &str, config: &Path, published: &str) {
    let (mut server, port) = serve(sandbox, name, config);
    let request = |method: &str, route: &str, host: &str| {
        let (code, headers, body) =
            http(connect(port), method, route, &format!("Host: {host}"), "");
        assert!(
            headers.contains("sandbox allow-scripts")
                && headers.contains("cache-control: no-store")
        );
        (code, body)
    };
    let path = published.strip_prefix(&format!("https://{HOST}")).unwrap();
    assert_eq!(request("GET", path, HOST), (200, PAGE.to_owned()));
    assert_eq!(request("HEAD", path, HOST), (200, String::new()));
    assert_eq!(request("POST", path, HOST).0, 404);
    assert_eq!(request("GET", path, "other.invalid").0, 404);
    assert_eq!(
        request("GET", path, &format!("{HOST}\r\nOrigin: null")).0,
        404
    );
    for route in [
        "/",
        "/.lock",
        "/../config/grove.json",
        &format!("{path}?query"),
    ] {
        assert_eq!(request("GET", route, HOST).0, 404);
    }
    assert_eq!(request("GET", path, HOST), (200, PAGE.to_owned()));
    assert!(server.0.try_wait().unwrap().is_none());
}

#[test]
fn large_pages_stay_a_week() {
    const DAY: u64 = 24 * 60 * 60;
    const STORE: u64 = 1024 * 1024 * 1024;
    // The large pages of a busy day.
    const LARGE: [u64; 7] = [
        14_000_000, 13_000_000, 11_000_000, 4_000_000, 4_000_000, 4_000_000, 1_000_000,
    ];
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let home = &sandbox.home().canonicalize().unwrap();
    let (pages, config) = settings(home);
    let receive = |size: u64| {
        let input = home.join("input");
        fs::File::create(&input).unwrap().set_len(size).unwrap();
        let mut cmd = sandbox.command(SLOP);
        cmd.args(["hologram", "receive", "--config"])
            .arg(&config)
            .stdin(Stdio::from(fs::File::open(&input).unwrap()));
        cmd
    };
    let publish = |size: u64, age: u64| {
        let receipt = url(&mut receive(size));
        let page = pages.join(receipt.rsplit('/').next().unwrap());
        assert_eq!(page.metadata().unwrap().len(), size);
        let file = fs::File::options().write(true).open(&page).unwrap();
        // The same size without its blocks, so the test needs little disk.
        file.set_len(0).unwrap();
        file.set_len(size).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age))
            .unwrap();
        page
    };
    let expired = publish(LARGE[0], 7 * DAY + 60);
    let mut week = vec![];
    for day in (0..7).rev() {
        // Half a day old at least, so the last day is still inside the seven.
        week.extend(LARGE.map(|size| publish(size, day * DAY + DAY / 2)));
    }
    assert!(!expired.exists(), "a page older than seven days stayed");
    assert!(week.iter().all(|page| page.exists()), "a page went early");

    let used: u64 = week.iter().map(|page| page.metadata().unwrap().len()).sum();
    let oldest = pages.join(format!("{}.html", "0".repeat(32)));
    let file = fs::File::create(&oldest).unwrap();
    file.set_len(STORE - used).unwrap();
    file.set_modified(std::time::SystemTime::now() - Duration::from_secs(7 * DAY - 600))
        .unwrap();
    let names = || fs::read_dir(&pages).unwrap().count();
    let before = names();
    let out = invoke(&mut receive(64 * 1024 * 1024 + 1), 1);
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_eq!(names(), before, "a refused page left or removed a file");
    invoke(
        sandbox
            .command(SLOP)
            .args(["hologram", "cleanup", "--config"])
            .arg(&config),
        0,
    );
    assert!(oldest.exists(), "a full store lost a page");
    week.push(publish(1, 0));
    assert!(!oldest.exists(), "the store has no limit");
    assert!(week.iter().all(|page| page.exists()), "a newer page went");
}

/// Asks for a page and stops at its first byte.
fn ask(port: u16, name: &str) -> BufReader<TcpStream> {
    let mut stream = connect(port);
    write!(stream, "GET /{name} HTTP/1.1\r\nHost: {HOST}\r\n\r\n").unwrap();
    let mut stream = BufReader::new(stream);
    let mut line = String::new();
    while line != "\r\n" {
        line.clear();
        assert!(stream.read_line(&mut line).unwrap() > 0, "no answer");
    }
    stream
}
#[test]
fn slow_readers() {
    const SIZE: u32 = 60_000_000;
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let home = &sandbox.home().canonicalize().unwrap();
    let (pages, config) = settings(home);
    // Each number is new, so a lost, doubled or foreign piece shows.
    let old: Vec<u8> = (0..SIZE / 4).flat_map(u32::to_le_bytes).collect();
    let names = ["0", "1"].map(|digit| format!("{}.html", digit.repeat(32)));
    let publish = |name: &str, bytes: &[u8]| {
        let part = pages.join(".part");
        fs::write(&part, bytes).unwrap();
        fs::set_permissions(&part, fs::Permissions::from_mode(0o640)).unwrap();
        fs::rename(part, pages.join(name)).unwrap();
    };
    names.iter().for_each(|name| publish(name, &old));
    let (server, port) = serve(&sandbox, "holodeck", &config);
    let rest = |mut stream| std::io::copy(&mut stream, &mut std::io::sink()).unwrap();
    std::thread::scope(|scope| {
        let (open, opened) = std::sync::mpsc::channel();
        let readers = [(); 8].map(|()| {
            let (open, name, old) = (open.clone(), &names[0], &old);
            scope.spawn(move || {
                let mut stream = ask(port, name);
                open.send(()).unwrap();
                let mut got = vec![0; 1_000_000];
                for (n, part) in old.chunks(got.len()).enumerate() {
                    stream.read_exact(&mut got).unwrap();
                    assert!(got == part, "wrong bytes in piece {n}");
                    // Slow for longer than two waits of the server.
                    if n < 22 {
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
                assert_eq!(stream.read(&mut got).unwrap(), 0);
            })
        });
        drop(open);
        for _ in 0..8 {
            opened.recv().expect("a reader failed");
        }
        let silent = ["", "GET / HTTP/1.1\r\nHost: "].map(|part| {
            let mut stream = connect(port);
            stream.write_all(part.as_bytes()).unwrap();
            stream
        });
        let stuck = ask(port, &names[0]);
        let stood = Instant::now();

        publish(&names[0], PAGE.as_bytes());
        assert_eq!(rest(ask(port, &names[0])), PAGE.len() as u64);
        assert!(readers.iter().all(|r| !r.is_finished()), "readers too fast");
        let pid = server.0.id().to_string();
        let out = invoke(Command::new("ps").args(["-o", "rss=", "-p", &pid]), 0);
        let kib: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        assert!(kib < 256 * 1024, "{kib} KiB for 8 slow readers");

        let changed = ask(port, &names[1]);
        let mut file = fs::File::options()
            .write(true)
            .open(pages.join(&names[1]))
            .unwrap();
        file.write_all(b"new").unwrap();
        assert!(rest(changed) < SIZE.into(), "a mix looks like a whole page");

        for mut stream in silent {
            assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        }
        // Reading would count as movement, so look only after the server must have closed.
        std::thread::sleep(Duration::from_secs(25).saturating_sub(stood.elapsed()));
        assert!(rest(stuck) < SIZE.into(), "a stuck reader keeps its place");
    });
}
