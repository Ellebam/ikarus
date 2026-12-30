//! Looks for the password in an answer, also when it is split over several parts.

use zeroize::Zeroizing;

pub struct Scan {
    needles: Vec<Zeroizing<Vec<u8>>>,
    /// The end of what came so far, when a needle could start there.
    held: Vec<u8>,
}

impl Scan {
    pub fn new(needles: Vec<Zeroizing<Vec<u8>>>) -> Self {
        Self {
            needles,
            held: Vec::new(),
        }
    }

    pub fn found(&self, text: &[u8]) -> bool {
        self.needles
            .iter()
            .any(|needle| text.windows(needle.len()).any(|part| part == &***needle))
    }

    /// Returns what is safe to pass on. None means that the password is in the answer.
    pub fn pass(&mut self, part: &[u8]) -> Option<Vec<u8>> {
        let mut text = std::mem::take(&mut self.held);
        text.extend(part);
        if self.found(&text) {
            return None;
        }
        let longest = self.needles.iter().map(|n| n.len()).max().unwrap_or(0);
        let hold = (1..=longest.min(text.len()))
            .rev()
            .find(|count| {
                let end = &text[text.len() - count..];
                self.needles.iter().any(|needle| needle.starts_with(end))
            })
            .unwrap_or(0);
        self.held = text.split_off(text.len() - hold);
        Some(text)
    }

    /// The rest after the last part.
    pub fn finish(self) -> Vec<u8> {
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan() -> Scan {
        Scan::new(vec![Zeroizing::new(b"abcabd".to_vec())])
    }

    #[test]
    fn a_password_in_pieces_is_found_and_no_piece_leaves() {
        let mut scan = scan();
        let mut out = Vec::new();
        let mut stopped = false;
        for byte in b"xxabcabcabdyy" {
            match scan.pass(&[*byte]) {
                Some(text) => out.extend(text),
                None => {
                    stopped = true;
                    break;
                }
            }
        }
        assert!(stopped);
        assert_eq!(out, b"xxabc");
    }

    #[test]
    fn other_text_passes_whole() {
        let mut scan = scan();
        let mut out = scan.pass(b"one abcab").unwrap();
        out.extend(scan.pass(b"x two abc").unwrap());
        out.extend(scan.finish());
        assert_eq!(out, b"one abcabx two abc");
    }
}
