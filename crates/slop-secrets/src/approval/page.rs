//! A change that is too long for the phone opens on the decision board, and only the board's answer counts.
#[cfg(test)]
mod tests;

use super::{EXCHANGE, Poll, Request, compose, random};
use crate::tier::Result;
use slop_core::api::{
    boardwire::{AgentReply, ApprovalPage, Operation},
    hex,
    process::clock,
};
use std::{cell::Cell, path::Path, time::Duration};

pub type Board = fn(Operation) -> std::result::Result<AgentReply, &'static str>;

pub(crate) const TOO_LONG: &str = "request exceeds page limit";
const OTHER: &str = "the approval page shows another change, nothing was sent";
const GONE: &str = "the approval page is gone, nothing was sent";
const SILENT: &str = "the approval page does not answer, nothing was sent";
const WINDOW: Duration = Duration::from_secs(ApprovalPage::SECONDS);
const LEAD: &str = "Open the page to answer. Approve here does not send the change.";
/// `ikarus action jira-write`, then the form and its target.
const NAME: usize = 3;

/// The page for `sent`, the exact arguments that go out after a yes.
pub(crate) fn document(
    r: &Request<'_>,
    sent: &[String],
    session: &str,
    cwd: &Path,
) -> Result<ApprovalPage> {
    let (name, rest) = r.args.split_at_checked(NAME).ok_or(TOO_LONG)?;
    let [form, target, ..] = rest else {
        return Err(TOO_LONG);
    };
    // Without lines of its own, a command shows each argument on one line.
    let pairs: Vec<(String, String)> = rest
        .chunks(2)
        .map(|pair| (pair[0].clone(), pair[1..].concat()))
        .collect();
    let whole = r.lines.is_empty();
    let shown = Request {
        args: if whole { name } else { r.args },
        lines: if whole { &pairs } else { r.lines },
        ..*r
    };
    let page = ApprovalPage {
        form: format!("{} {form}", name[NAME - 1]),
        target: target.clone(),
        text: compose(&shown, session, cwd)?,
        command: hex::sha256(serde_json::json!(sent).to_string()),
    };
    if page.bytes().len() > ApprovalPage::LIMIT {
        return Err(TOO_LONG);
    }
    Ok(page)
}

/// An open page. Its key never leaves this process, and the board forgets the page when this ends.
pub(super) struct Shown {
    board: Board,
    id: String,
    key: String,
    digest: String,
    url: String,
    opened: Duration,
    failures: Cell<u8>,
    /// The board forgets the page when it hands out the answer.
    taken: Cell<bool>,
}
impl Shown {
    pub(super) fn open(board: Board, page: ApprovalPage) -> Result<Self> {
        let (key, digest, opened) = (random()?, page.digest(), clock());
        let request = Operation::ApprovalOpen {
            page: Box::new(page),
            key: hex::sha256(&key),
        };
        let reply = board(request).map_err(|e| match e {
            "board unreachable" => "the decision board is unreachable, nothing was sent",
            _ => "the decision board cannot show this change, nothing was sent",
        })?;
        let AgentReply::ApprovalOpened { id, url } = reply else {
            return Err(GONE);
        };
        let shown = Self {
            board,
            id,
            key,
            digest,
            url,
            opened,
            failures: Cell::new(0),
            taken: Cell::new(false),
        };
        let safe = shown.url.starts_with("https://")
            && super::safe(&shown.url)
            && !shown.url.contains(|c: char| !c.is_ascii_graphic())
            && hex::is_lower_hex(&shown.id, 32)
            && shown.url.ends_with(&format!("/approval/{}", shown.id));
        safe.then_some(shown).ok_or(GONE)
    }
    /// What the phone shows instead of the change.
    pub(super) fn message(&self, r: &Request<'_>, session: &str, cwd: &Path) -> Result<String> {
        let lines = [("Page".to_owned(), self.url.clone())];
        let short = Request {
            args: r.args.get(..NAME + 2).ok_or(TOO_LONG)?,
            lines: &lines,
            ..*r
        };
        Ok(format!("{LEAD}\n{}", compose(&short, session, cwd)?))
    }
    pub(super) fn answer(&self) -> Result<Poll> {
        let ask = Operation::ApprovalAnswer {
            id: self.id.clone(),
            key: self.key.clone(),
        };
        match (self.board)(ask) {
            Ok(AgentReply::ApprovalAnswer { digest, approved }) => {
                self.failures.set(0);
                self.taken.set(approved.is_some());
                if digest != self.digest {
                    return Err(OTHER);
                }
                Ok(approved.map_or(Poll::Pending, Poll::Decided))
            }
            // The board forgets the page at its end, while this still waits a moment.
            _ if clock().saturating_sub(self.opened) + EXCHANGE >= WINDOW => Ok(Poll::Pending),
            Err("board refused request") => Err(GONE),
            _ => {
                self.failures.set(self.failures.get() + 1);
                if self.failures.get() >= 3 {
                    return Err(SILENT);
                }
                Ok(Poll::Pending)
            }
        }
    }
    /// The yes counts for `page` alone.
    pub(super) fn covers(&self, page: &ApprovalPage) -> Result<()> {
        (page.digest() == self.digest).then_some(()).ok_or(OTHER)
    }
}
impl Drop for Shown {
    fn drop(&mut self) {
        if self.taken.get() {
            return;
        }
        let _ = (self.board)(Operation::ApprovalClose {
            id: std::mem::take(&mut self.id),
            key: std::mem::take(&mut self.key),
        });
    }
}
