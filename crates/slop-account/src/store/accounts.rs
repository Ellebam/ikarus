//! Accounts and the names that lead to them. An account has a number of its own. Names come and go.

use super::{Account, Store};
use crate::Result;
use aws_lc_rs::rand;
use rusqlite::{Connection, OptionalExtension, params};
use std::fmt::Write;

const LONGEST: usize = 200;
/// Orca shows a mail address beside an account. It gets the first name in the private network.
pub(super) const SHOWN_AS: &str = "coalesce((SELECT n.name FROM names n
    WHERE n.account = a.id AND n.issuer = '' ORDER BY n.since, n.name LIMIT 1), a.id)";

/// A name in the private network, or the number of a person at a sign-in service.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    /// Empty for the private network.
    issuer: String,
    name: String,
}

#[derive(Debug)]
pub struct Computer {
    pub signin: String,
    pub label: String,
    pub since: String,
}

#[derive(Debug)]
pub struct Listed {
    pub id: String,
    pub allowed: bool,
    pub since: String,
    /// Issuer and name.
    pub names: Vec<(String, String)>,
    pub computers: Vec<Computer>,
}

impl Name {
    pub fn network(login: &str) -> Self {
        Self {
            issuer: String::new(),
            name: login.to_ascii_lowercase(),
        }
    }

    pub fn signin(issuer: &str, number: &str) -> Self {
        Self {
            issuer: issuer.into(),
            name: number.into(),
        }
    }

    /// As somebody typed it on the server.
    pub fn typed(issuer: Option<&str>, name: &str) -> Result<Self> {
        let clean = |text: &str| {
            !text.is_empty() && text.len() <= LONGEST && text.chars().all(|c| c.is_ascii_graphic())
        };
        if !clean(name) {
            return Err("a name has 1 to 200 plain signs and no space".into());
        }
        let Some(issuer) = issuer else {
            return Ok(Self::network(name));
        };
        if !clean(issuer) || !issuer.starts_with("https://") || issuer.ends_with('/') {
            return Err("give the issuer as https://name/path, without a slash at the end".into());
        }
        Ok(Self::signin(issuer, name))
    }
}

/// The account that a name leads to, when it may do something.
pub(super) fn member(db: &Connection, name: &Name) -> rusqlite::Result<Option<Account>> {
    db.query_row(
        &format!(
            "SELECT a.id, {SHOWN_AS}, a.since FROM names k JOIN accounts a ON a.id = k.account
             WHERE k.issuer = ? AND k.name = ? AND a.allowed = 1"
        ),
        [&name.issuer, &name.name],
        |r| {
            Ok(Account {
                id: r.get(0)?,
                shown_as: r.get(1)?,
                since: r.get(2)?,
            })
        },
    )
    .optional()
}

/// The number of an account, found by this number or by a name in the private network.
fn find(db: &Connection, who: &str) -> Result<String> {
    let found = db
        .query_row(
            "SELECT id FROM accounts WHERE id = ?1
             UNION ALL SELECT account FROM names WHERE issuer = '' AND name = ?2 LIMIT 1",
            [who, &who.to_ascii_lowercase()],
            |r| r.get(0),
        )
        .optional()?;
    found.ok_or_else(|| "no account has this number or name, connect the name first".into())
}

/// Letters and digits only, because people type it behind a command.
fn number() -> Result<String> {
    let mut bytes = [0; 8];
    rand::fill(&mut bytes).map_err(|_| "no random numbers")?;
    Ok(bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    }))
}

impl Store {
    /// Lets a name lead to an account, or to a new one that may do nothing yet. Gives its number.
    pub fn connect(&mut self, name: &Name, to: Option<&str>, now: i64) -> Result<String> {
        let tx = self.write()?;
        let taken = "SELECT account FROM names WHERE issuer = ? AND name = ?";
        let taken: Option<String> = tx
            .query_row(taken, [&name.issuer, &name.name], |r| r.get(0))
            .optional()?;
        if let Some(account) = taken {
            return Err(format!("this name is connected to account {account} already").into());
        }
        let account = match to {
            Some(who) => find(&tx, who)?,
            None => {
                let new = number()?;
                tx.execute(
                    "INSERT INTO accounts (id, allowed, since) VALUES (?, 0, ?)",
                    params![new, now],
                )?;
                new
            }
        };
        tx.execute(
            "INSERT INTO names (issuer, name, account, since) VALUES (?, ?, ?, ?)",
            params![name.issuer, name.name, account, now],
        )?;
        tx.commit()?;
        Ok(account)
    }

    /// The name leads nowhere afterwards. The account and its computers stay.
    pub fn disconnect(&mut self, name: &Name) -> Result<()> {
        let gone = self.0.execute(
            "DELETE FROM names WHERE issuer = ? AND name = ?",
            [&name.issuer, &name.name],
        )?;
        if gone == 0 {
            return Err("this name is not connected".into());
        }
        Ok(())
    }

    pub fn allow(&mut self, who: &str) -> Result<()> {
        let account = find(&self.0, who)?;
        self.0
            .execute("UPDATE accounts SET allowed = 1 WHERE id = ?", [account])?;
        Ok(())
    }

    /// Switches an account off and ends all its sign-ins.
    pub fn remove(&mut self, who: &str) -> Result<()> {
        let tx = self.write()?;
        let account = find(&tx, who)?;
        tx.execute("UPDATE accounts SET allowed = 0 WHERE id = ?", [&account])?;
        tx.execute("DELETE FROM signins WHERE account = ?", [&account])?;
        tx.execute(
            "UPDATE requests SET status = 'closed', code = NULL WHERE account = ? AND status = 'approved'",
            [&account],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The account of a name when it is allowed.
    pub fn member(&self, name: &Name) -> Result<Option<Account>> {
        Ok(member(&self.0, name)?)
    }

    pub fn show(&self) -> Result<Vec<Listed>> {
        let day = "strftime('%Y-%m-%d %H:%M UTC', since / 1000, 'unixepoch')";
        let mut accounts = self.0.prepare(&format!(
            "SELECT id, allowed, {day} FROM accounts ORDER BY since, id"
        ))?;
        let mut names = self.0.prepare(
            "SELECT issuer, name FROM names WHERE account = ? ORDER BY issuer, since, name",
        )?;
        let mut computers = self.0.prepare(&format!(
            "SELECT id, label, {} FROM signins WHERE account = ? ORDER BY created",
            day.replace("since", "created")
        ))?;
        let rows =
            accounts.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?;
        rows.map(|row| {
            let (id, allowed, since) = row?;
            let names = names
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let computers = computers
                .query_map([&id], |r| {
                    Ok(Computer {
                        signin: r.get(0)?,
                        label: r.get(1)?,
                        since: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Listed {
                id,
                allowed,
                since,
                names,
                computers,
            })
        })
        .collect()
    }
}
