//! A plugin for tests. It does what the caller says and tells what came out.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::process::Command;

use keyward_plugin::{Allowed, Description, Keeper, Plugin, Settings, Value, Want, run};

struct Echo;

impl Plugin for Echo {
    fn describe() -> Description {
        let words = ["push", "pull"].map(String::from).to_vec();
        Description {
            socket: true,
            // The same program under another name gets the wider sandbox of a plugin with network.
            network: std::env::args()
                .next()
                .is_some_and(|name| name.ends_with("net")),
            programs: [("sh".into(), words)].into(),
        }
    }

    fn check(settings: Settings, _secret: &Value) -> Result<Settings, String> {
        if settings.contains_key("to") {
            Ok(settings)
        } else {
            Err("Say to=NAME.".into())
        }
    }

    fn connect(
        _uses: Vec<Allowed>,
        _token: Option<String>,
        client: UnixStream,
        keeper: &mut Keeper,
    ) -> io::Result<()> {
        let mut output = client.try_clone()?;
        for line in BufReader::new(client).lines() {
            let line = line?;
            let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
            let answer = match word {
                "read" | "change" => {
                    let want = Want {
                        number: Some(0),
                        change: word == "change",
                        text: rest.into(),
                    };
                    match keeper.ask(&want)? {
                        Ok(value) => format!("value {}", String::from_utf8_lossy(value.bytes())),
                        Err(text) => format!("no {text}"),
                    }
                }
                "open" => shown(fs::read(rest).map(|_| ())),
                "list" => shown(fs::read_dir(rest).map(|_| ())),
                "write" => shown(fs::write(rest, "x")),
                "socket" => shown(UnixStream::connect(rest).map(|_| ())),
                "net" => shown(TcpStream::connect(rest).map(|_| ())),
                "wait" => shown(TcpListener::bind(rest).map(|_| ())),
                "start" => shown(Command::new(rest).output().map(|_| ())),
                _ => "no such word".into(),
            };
            writeln!(output, "{answer}")?;
        }
        Ok(())
    }
}

fn shown(result: io::Result<()>) -> String {
    result.map_or_else(|e| format!("closed {e}"), |()| "open".into())
}

fn main() -> io::Result<()> {
    let mut words = std::env::args();
    // Under this name it takes its time to describe itself.
    if words.next().is_some_and(|name| name.ends_with("late")) && words.next().is_some() {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let mut words = std::env::args();
    // Under this name it says that it runs and lets the service wait before it takes its job.
    if words.next().is_some_and(|name| name.ends_with("slow")) && words.next().is_none() {
        println!("started");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    run::<Echo>()
}
