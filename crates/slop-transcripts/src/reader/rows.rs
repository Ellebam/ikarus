use super::{LARGE, Unavailable, regular};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

/// Hands each row of a log of any size to the caller and keeps one row at a time.
/// The answer is the number of rows that are too long or no JSON. A last row without its end is still being written.
pub fn rows(store: &Path, each: &mut dyn FnMut(&Value)) -> Result<usize, Unavailable> {
    rows_within(store, LARGE, each)
}

fn rows_within(
    store: &Path,
    longest: usize,
    each: &mut dyn FnMut(&Value),
) -> Result<usize, Unavailable> {
    let mut reader = BufReader::with_capacity(1 << 18, regular(store).map_err(|_| Unavailable)?);
    let mut line = Vec::new();
    let mut skipped = 0;
    loop {
        line.clear();
        let mut part = reader.by_ref().take(longest as u64 + 1);
        if part.read_until(b'\n', &mut line).map_err(|_| Unavailable)? == 0 {
            return Ok(skipped);
        }
        if line.last() != Some(&b'\n') {
            if line.len() <= longest {
                return Ok(skipped);
            }
            skipped += 1;
            reader.skip_until(b'\n').map_err(|_| Unavailable)?;
        } else if !line.trim_ascii().is_empty() {
            match serde_json::from_slice(&line) {
                Ok(row) => each(&row),
                Err(_) => skipped += 1,
            }
        }
    }
}

#[test]
fn a_bad_row_is_counted_and_the_rows_behind_it_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("log.jsonl");
    let long = format!("\"{}\"", "x".repeat(40));
    // The last row has no end yet.
    std::fs::write(&path, format!("1\n{long}\nno row\n\n2\n{long}{long}\n3\n4")).unwrap();
    let mut seen = Vec::new();
    let skipped = rows_within(&path, 20, &mut |row| seen.push(row.as_u64())).ok();
    assert_eq!((skipped, seen), (Some(3), vec![Some(1), Some(2), Some(3)]));
    assert!(rows(&path.with_extension("gone"), &mut |_| ()).is_err());
}
