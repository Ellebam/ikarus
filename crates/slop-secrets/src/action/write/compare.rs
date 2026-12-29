use serde_json::{Value, json};

const MAX_PLACES: usize = 10;
const MAX_EXCERPT: usize = 200;
/// How far to look for the next equal piece before the rest counts as one place.
const REACH: usize = 60;

fn pieces(text: &str) -> Vec<&str> {
    let mut start = 0;
    let mut found = vec![];
    for (i, _) in text.match_indices(['<', '\n']).filter(|(i, _)| *i > 0) {
        found.push(&text[start..i]);
        start = i;
    }
    found.push(&text[start..]);
    found
}
fn excerpt(pieces: &[&str]) -> String {
    let text = pieces.concat();
    let mut short = text.chars().take(MAX_EXCERPT).collect::<String>();
    if short.len() < text.len() {
        short.push('…');
    }
    short
}

/// Where the text at the server differs from the text that was sent.
pub(super) fn places(sent: &str, found: &str) -> Value {
    let (a, b) = (pieces(sent), pieces(found));
    let (mut i, mut j) = (0, 0);
    let mut places = vec![];
    while i < a.len() || j < b.len() {
        if a.get(i) == b.get(j) {
            (i, j) = (i + 1, j + 1);
            continue;
        }
        if places.len() == MAX_PLACES {
            places.push(json!("more places differ"));
            break;
        }
        let equal = |x: usize, y: usize| a.get(i + x).is_some_and(|p| b.get(j + y) == Some(p));
        let (x, y) = (1..=REACH)
            .flat_map(|sum| (0..=sum).map(move |x| (x, sum - x)))
            .find(|&(x, y)| equal(x, y))
            .unwrap_or((a.len() - i.min(a.len()), b.len() - j.min(b.len())));
        places.push(json!({
            "sent": excerpt(&a[i.min(a.len())..(i + x).min(a.len())]),
            "found": excerpt(&b[j.min(b.len())..(j + y).min(b.len())]),
        }));
        (i, j) = (i + x, j + y);
    }
    places.into()
}
