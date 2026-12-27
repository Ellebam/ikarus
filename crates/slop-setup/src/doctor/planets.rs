use super::read;
use serde_json::Value;
use slop_core::api::{paths::Paths, planets::Names};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    time::Duration,
};

const LIMIT: u64 = 16 * 1024 * 1024;

/// The answer of a server on this computer. No server, another program or a refusal gives nothing.
fn get(port: u16, path: &str) -> Option<Value> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(1)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut bytes = vec![];
    stream.take(LIMIT).read_to_end(&mut bytes).ok()?;
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&bytes[..end]).ok()?;
    if head.split_ascii_whitespace().nth(1) != Some("200") {
        return None;
    }
    serde_json::from_slice(&bytes[end + 4..]).ok()
}

/// What a server shows other than the planet files of this computer.
fn compare(server: &str, own: &Names, answer: &Value) -> Vec<String> {
    let clashes = answer["planetClashes"].as_array().into_iter().flatten();
    let mut rows: Vec<_> = clashes
        .filter_map(Value::as_str)
        .map(|clash| {
            format!("planet-names:{server}: problem, {clash} Keep one name, in plot.toml, and remove IKARUS_PLANETS")
        })
        .collect();
    for (key, name) in own {
        let shown = answer["planets"][key].as_str().unwrap_or(key);
        if shown != name {
            rows.push(format!(
                "planet-names:{server}: problem, shows {shown:?} for planet {key:?} instead of {name:?}, install and restart the server and its sender"
            ));
        }
    }
    if rows.is_empty() && !own.is_empty() {
        rows.push(format!("planet-names:{server}: ok"));
    }
    rows
}

pub(super) fn rows(home: &Path) -> Vec<String> {
    let own = match Paths::new(home).and_then(|paths| crate::render::names::read(&paths)) {
        Ok(own) => own,
        Err(e) => return vec![format!("planet-names: problem, {e}")],
    };
    let viewer = std::env::var("IKARUS_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(8790);
    let board = Paths::new(home)
        .ok()
        .and_then(|paths| read(&paths.config().join("board.json"), false).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|settings| settings["port"].as_u64()?.try_into().ok())
        .unwrap_or(8447);
    [
        ("star-map", viewer, "/api/config"),
        ("board", board, "/api/questions"),
    ]
    .into_iter()
    .filter_map(|(server, port, path)| Some(compare(server, &own, &get(port, path)?)))
    .flatten()
    .collect()
}

#[test]
fn a_server_with_another_name_is_named() {
    let own: Names = [("garden".to_owned(), "The Garden".to_owned())].into();
    let of = |answer: Value| compare("star-map", &own, &answer);
    let good = serde_json::json!({"planets":{"garden":"The Garden","shed":"Shed"}});
    assert_eq!(of(good.clone()), ["planet-names:star-map: ok"]);
    assert!(compare("board", &Names::new(), &good).is_empty());
    for (answer, shown) in [
        (serde_json::json!({}), "garden"),
        (serde_json::json!({"planets":{"garden":"Old"}}), "Old"),
    ] {
        let rows = of(answer);
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0].contains(&format!("shows {shown:?} for planet \"garden\"")),
            "{rows:?}"
        );
    }
    let mut clash = good;
    clash["planetClashes"] = serde_json::json!(["two names."]);
    assert!(of(clash)[0].contains("problem, two names."));
}
