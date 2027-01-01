//! Accounts, sign-ins and their passes. Every writing call is one transaction, so a stop in the
//! middle leaves the old state or the new one. Passes are kept only as hashes.

use crate::{Result, private_file};
use aws_lc_rs::rand;
use base64::prelude::*;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::os::unix::fs::OpenOptionsExt;
use std::{fs::OpenOptions, path::Path, time::Duration};

#[cfg(test)]
mod tests;

const MINUTE: i64 = 60_000;
/// Length of the number of a request.
pub const NUMBER: usize = 16;
pub const REQUEST_LIFE: i64 = 10 * MINUTE;
const CODE_LIFE: i64 = 5 * MINUTE;
const ACCESS_LIFE: i64 = 60 * MINUTE;
const REFRESH_LIFE: i64 = 30 * 24 * 60 * MINUTE;
/// How long the pass before the newest one still works when the answer to its renewal was lost.
const GRACE: i64 = 5 * MINUTE;
const OPEN_PER_ADDRESS: i64 = 5;
const STARTS_PER_ADDRESS: i64 = 20;
const OPEN_IN_ALL: i64 = 1000;
/// With the ended ones, so that the file cannot grow without end.
const STARTS_IN_ALL: i64 = 10_000;
/// No letters or digits that look alike. 32 signs, so each one carries five random bits.
const SIGNS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub struct Store(Connection);

#[derive(Clone, Debug)]
pub struct NewRequest {
    pub challenge: String,
    pub state: String,
    pub nonce: String,
    pub profile: String,
    pub label: String,
    pub platform: String,
    pub address: String,
}

#[derive(Debug)]
pub struct Started {
    pub id: String,
    pub claim: String,
    pub user_code: String,
}

#[derive(Debug)]
pub enum Start {
    New(Started),
    /// This address has too many.
    Limited,
    /// All addresses together have too many.
    Full,
}

#[derive(Debug)]
pub enum Poll {
    Unknown,
    Pending,
    Denied,
    Expired,
    Approved(String),
}

#[derive(Debug)]
pub struct Waiting {
    pub id: String,
    pub label: String,
    pub platform: String,
    pub address: String,
    pub created: i64,
}

pub struct Exchange {
    pub code: String,
    pub verifier: String,
    pub state: String,
    pub nonce: String,
    pub profile: String,
    pub machine: Option<String>,
    pub computer_key: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: String,
    pub login: String,
    pub since: i64,
}

#[derive(Debug)]
pub struct Session {
    pub signin: String,
    pub account: Account,
    pub access: String,
    pub refresh: String,
    /// End of the access pass.
    pub expires: i64,
}

#[derive(Debug)]
pub struct Member {
    pub signin: String,
    pub account: Account,
    pub computer_key: Option<String>,
}

#[derive(Debug)]
pub enum Refusal {
    Unknown,
    /// The pass is good, but its sign-in called too often. Nothing was changed.
    TooOften,
    /// The pass told of a theft or its time was over, so its whole sign-in ended.
    Ended(String),
}

#[derive(Debug)]
pub struct Computer {
    pub signin: String,
    pub label: String,
    pub created: i64,
}

#[derive(Debug)]
pub struct Listed {
    pub login: String,
    pub allowed: bool,
    pub computers: Vec<Computer>,
}

/// A pass with its sign-in, as one row.
struct Shown {
    kind: String,
    pair: i64,
    trap: bool,
    expires: i64,
    signin: String,
    newest: i64,
    parent: Option<i64>,
    renewed: Option<i64>,
    used: bool,
    computer_key: Option<String>,
    account: Account,
    allowed: bool,
}

impl Shown {
    /// The newest renewal pass, or the one before it while the answer with the newest may be lost.
    /// Every other one is in two hands or too old.
    fn renews(&self, now: i64) -> bool {
        let first = self.pair == self.newest && self.expires > now;
        let again = Some(self.pair) == self.parent
            && !self.used
            && self.renewed.is_some_and(|at| (now - at).abs() <= GRACE);
        !self.trap && (first || again)
    }
}

/// 256 random bits for a pass, a code or a claim.
pub fn secret() -> Result<String> {
    let mut bytes = [0; 32];
    rand::fill(&mut bytes).map_err(|_| "no random numbers")?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

fn number() -> Result<String> {
    let mut bytes = [0; 12];
    rand::fill(&mut bytes).map_err(|_| "no random numbers")?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

fn user_code() -> Result<String> {
    let mut bytes = [0; 8];
    rand::fill(&mut bytes).map_err(|_| "no random numbers")?;
    let signs = bytes.map(|b| char::from(SIGNS[usize::from(b) % SIGNS.len()]));
    let (left, right) = signs.split_at(4);
    Ok(format!(
        "{}-{}",
        String::from_iter(left),
        String::from_iter(right)
    ))
}

fn hash(secret: &str) -> Vec<u8> {
    Sha256::digest(secret).to_vec()
}

/// S256 of RFC 7636.
pub fn challenge(verifier: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

fn account(tx: &Connection, login: &str) -> rusqlite::Result<Option<Account>> {
    tx.query_row(
        "SELECT id, login, since FROM accounts WHERE login = ? AND allowed = 1",
        [login.to_ascii_lowercase()],
        |r| {
            Ok(Account {
                id: r.get(0)?,
                login: r.get(1)?,
                since: r.get(2)?,
            })
        },
    )
    .optional()
}

fn shown(db: &Connection, pass: &str) -> rusqlite::Result<Option<Shown>> {
    db.query_row(
        "SELECT p.kind, p.pair, p.trap, p.expires, s.id, s.pair, s.parent, s.renewed, s.used,
                s.computer_key, a.id, a.login, a.since, a.allowed
         FROM passes p JOIN signins s ON s.id = p.signin JOIN accounts a ON a.id = s.account
         WHERE p.hash = ?",
        [hash(pass)],
        |r| {
            Ok(Shown {
                kind: r.get(0)?,
                pair: r.get(1)?,
                trap: r.get(2)?,
                expires: r.get(3)?,
                signin: r.get(4)?,
                newest: r.get(5)?,
                parent: r.get(6)?,
                renewed: r.get(7)?,
                used: r.get(8)?,
                computer_key: r.get(9)?,
                account: Account {
                    id: r.get(10)?,
                    login: r.get(11)?,
                    since: r.get(12)?,
                },
                allowed: r.get(13)?,
            })
        },
    )
    .optional()
}

fn end(tx: &Connection, signin: &str) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM signins WHERE id = ?", [signin])
        .map(drop)
}

/// Makes the two passes of one pair.
fn issue(tx: &Connection, now: i64, signin: &str, account: Account, pair: i64) -> Result<Session> {
    let (access, refresh, expires) = (secret()?, secret()?, now + ACCESS_LIFE);
    let mut insert = tx.prepare_cached(
        "INSERT INTO passes (hash, signin, kind, pair, expires) VALUES (?, ?, ?, ?, ?)",
    )?;
    insert.execute(params![hash(&access), signin, "access", pair, expires])?;
    insert.execute(params![
        hash(&refresh),
        signin,
        "refresh",
        pair,
        now + REFRESH_LIFE
    ])?;
    Ok(Session {
        signin: signin.into(),
        account,
        access,
        refresh,
        expires,
    })
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        // SQLite gives its side files the mode of this one.
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)?;
        private_file(path)?;
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        db.execute_batch(include_str!("schema.sql"))?;
        Ok(Self(db))
    }

    fn write(&mut self) -> rusqlite::Result<Transaction<'_>> {
        self.0
            .transaction_with_behavior(TransactionBehavior::Immediate)
    }

    pub fn allow(&mut self, login: &str, now: i64) -> Result<()> {
        self.0.execute(
            "INSERT INTO accounts (id, login, allowed, since) VALUES (?, ?, 1, ?)
             ON CONFLICT (login) DO UPDATE SET allowed = 1",
            params![number()?, login.to_ascii_lowercase(), now],
        )?;
        Ok(())
    }

    /// Takes an account off the list and ends all its sign-ins. Says whether it was known.
    pub fn remove(&mut self, login: &str) -> Result<bool> {
        let tx = self.write()?;
        let Some(account) = account(&tx, login)? else {
            return Ok(false);
        };
        tx.execute(
            "UPDATE accounts SET allowed = 0 WHERE id = ?",
            [&account.id],
        )?;
        tx.execute("DELETE FROM signins WHERE account = ?", [&account.id])?;
        tx.execute(
            "UPDATE requests SET status = 'closed', code = NULL WHERE account = ? AND status = 'approved'",
            [&account.id],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// The account of a login that is on the list.
    pub fn member(&self, login: &str) -> Result<Option<Account>> {
        Ok(account(&self.0, login)?)
    }

    pub fn show(&self) -> Result<Vec<Listed>> {
        let mut accounts = self
            .0
            .prepare("SELECT id, login, allowed FROM accounts ORDER BY login")?;
        let mut computers = self
            .0
            .prepare("SELECT id, label, created FROM signins WHERE account = ? ORDER BY created")?;
        let rows =
            accounts.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?;
        rows.map(|row| {
            let (id, login, allowed) = row?;
            let computers = computers
                .query_map([id], |r| {
                    Ok(Computer {
                        signin: r.get(0)?,
                        label: r.get(1)?,
                        created: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Listed {
                login,
                allowed,
                computers,
            })
        })
        .collect()
    }

    pub fn start(&mut self, now: i64, ask: &NewRequest) -> Result<Start> {
        let recent = now - REQUEST_LIFE;
        // Every request lives as long as the window of the limits, so one look at the end is enough.
        let (open, mine, waiting, all): (i64, i64, i64, i64) = self.0.query_row(
            "SELECT (SELECT count(*) FROM requests WHERE address = ?1 AND expires > ?2
                       AND status IN ('pending', 'approved')),
                    (SELECT count(*) FROM requests WHERE address = ?1 AND expires > ?2),
                    (SELECT count(*) FROM requests WHERE expires > ?2
                       AND status IN ('pending', 'approved')),
                    (SELECT count(*) FROM requests WHERE expires > ?2)",
            params![ask.address, now],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        if open >= OPEN_PER_ADDRESS || mine >= STARTS_PER_ADDRESS {
            return Ok(Start::Limited);
        }
        if waiting >= OPEN_IN_ALL || all >= STARTS_IN_ALL {
            return Ok(Start::Full);
        }
        let new = Started {
            id: number()?,
            claim: secret()?,
            user_code: user_code()?,
        };
        let tx = self.write()?;
        tx.execute("DELETE FROM requests WHERE expires <= ?", [recent])?;
        tx.execute(
            "INSERT INTO requests (id, claim, user_code, challenge, state, nonce, profile, label,
                                   platform, address, created, expires, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending')",
            params![
                new.id,
                hash(&new.claim),
                new.user_code,
                ask.challenge,
                ask.state,
                ask.nonce,
                ask.profile,
                ask.label,
                ask.platform,
                ask.address,
                now,
                now + REQUEST_LIFE
            ],
        )?;
        tx.commit()?;
        Ok(Start::New(new))
    }

    pub fn poll(&mut self, now: i64, id: &str, claim: &str) -> Result<Poll> {
        let found: Option<(String, i64)> = self
            .0
            .query_row(
                "SELECT status, expires FROM requests WHERE id = ? AND claim = ?",
                params![id, hash(claim)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((status, expires)) = found else {
            return Ok(Poll::Unknown);
        };
        match status.as_str() {
            "denied" => return Ok(Poll::Denied),
            "pending" if expires > now => return Ok(Poll::Pending),
            "approved" if expires > now => (),
            _ => return Ok(Poll::Expired),
        }
        // A new code each time, because the answer with the last one can be lost.
        let code = secret()?;
        let changed = self.0.execute(
            "UPDATE requests SET code = ?, code_expires = ? WHERE id = ? AND status = 'approved'",
            params![hash(&code), expires.min(now + CODE_LIFE), id],
        )?;
        Ok(if changed == 1 {
            Poll::Approved(code)
        } else {
            Poll::Expired
        })
    }

    /// Stops a request. Says whether the claim was right.
    pub fn close(&mut self, id: &str, claim: &str) -> Result<bool> {
        let known: bool = self.0.query_row(
            "SELECT EXISTS (SELECT 1 FROM requests WHERE id = ? AND claim = ?)",
            params![id, hash(claim)],
            |r| r.get(0),
        )?;
        if known {
            self.0.execute(
                "UPDATE requests SET status = 'closed', code = NULL
                 WHERE id = ? AND status IN ('pending', 'approved')",
                [id],
            )?;
        }
        Ok(known)
    }

    /// The waiting request with the code that a person typed.
    pub fn look(&self, now: i64, user_code: &str) -> Result<Option<Waiting>> {
        Ok(self
            .0
            .query_row(
                "SELECT id, label, platform, address, created FROM requests
                 WHERE user_code = ? AND status = 'pending' AND expires > ?",
                params![user_code, now],
                |r| {
                    Ok(Waiting {
                        id: r.get(0)?,
                        label: r.get(1)?,
                        platform: r.get(2)?,
                        address: r.get(3)?,
                        created: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    /// The yes or no of a person. Says whether it counted.
    pub fn answer(&mut self, now: i64, login: &str, id: &str, yes: bool) -> Result<bool> {
        let tx = self.write()?;
        let Some(account) = account(&tx, login)? else {
            return Ok(false);
        };
        let changed = tx.execute(
            "UPDATE requests SET status = ?, account = ?
             WHERE id = ? AND status = 'pending' AND expires > ?",
            params![if yes { "approved" } else { "denied" }, account.id, id, now],
        )?;
        tx.commit()?;
        Ok(changed == 1)
    }

    /// Turns the one-time code into a sign-in.
    pub fn exchange(&mut self, now: i64, ask: &Exchange) -> Result<Option<Session>> {
        let code = hash(&ask.code);
        let wanted = params![
            code,
            now,
            challenge(&ask.verifier),
            ask.state,
            ask.nonce,
            ask.profile
        ];
        let select = "SELECT r.id, r.label, a.id, a.login, a.since
             FROM requests r JOIN accounts a ON a.id = r.account AND a.allowed = 1
             WHERE r.code = ? AND r.status = 'approved' AND r.code_expires > ? AND r.challenge = ?
               AND r.state = ? AND r.nonce = ? AND r.profile = ?";
        let known = self.0.prepare_cached(select)?.exists(wanted)?;
        if !known {
            return Ok(None);
        }
        let tx = self.write()?;
        let found: Option<(String, String, Account)> = tx
            .query_row(select, wanted, |r| {
                let account = Account {
                    id: r.get(2)?,
                    login: r.get(3)?,
                    since: r.get(4)?,
                };
                Ok((r.get(0)?, r.get(1)?, account))
            })
            .optional()?;
        let Some((request, label, account)) = found else {
            return Ok(None);
        };
        tx.execute(
            "UPDATE requests SET status = 'claimed', code = NULL WHERE id = ?",
            [&request],
        )?;
        // When the answer to an earlier exchange was lost, its sign-in would stay without an owner.
        tx.execute(
            "DELETE FROM signins WHERE account = ? AND machine = ? AND profile = ?",
            params![account.id, ask.machine, ask.profile],
        )?;
        let signin = number()?;
        tx.execute(
            "INSERT INTO signins (id, account, machine, profile, computer_key, label, created, pair, used)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1, 0)",
            params![
                signin,
                account.id,
                ask.machine,
                ask.profile,
                ask.computer_key,
                label,
                now
            ],
        )?;
        let session = issue(&tx, now, &signin, account, 1)?;
        tx.commit()?;
        Ok(Some(session))
    }

    /// Makes a new pair of passes. `may` is asked only for a good pass, so a limit hides no theft.
    pub fn renew(
        &mut self,
        now: i64,
        pass: &str,
        computer_key: Option<&str>,
        may: impl FnOnce(&str) -> bool,
    ) -> Result<std::result::Result<Session, Refusal>> {
        if shown(&self.0, pass)?.is_none() {
            return Ok(Err(Refusal::Unknown));
        }
        let tx = self.write()?;
        let Some(pass) = shown(&tx, pass)? else {
            return Ok(Err(Refusal::Unknown));
        };
        if pass.kind != "refresh" && !pass.trap {
            return Ok(Err(Refusal::Unknown));
        }
        // The person said yes to one computer. Another key is another computer.
        let other = computer_key.is_some_and(|key| {
            pass.computer_key
                .as_deref()
                .is_some_and(|known| known != key)
        });
        if other || !pass.allowed || !pass.renews(now) {
            end(&tx, &pass.signin)?;
            tx.commit()?;
            return Ok(Err(Refusal::Ended(pass.signin)));
        }
        if !may(&pass.signin) {
            return Ok(Err(Refusal::TooOften));
        }
        // An old pass stays a trap for another thirty days after its end.
        tx.execute(
            "DELETE FROM passes WHERE expires <= ?",
            [now - REFRESH_LIFE],
        )?;
        let pair = pass.newest + 1;
        if pass.pair == pass.newest {
            tx.execute(
                "UPDATE signins SET parent = pair, renewed = ? WHERE id = ?",
                params![now, pass.signin],
            )?;
            tx.execute(
                "DELETE FROM passes WHERE signin = ? AND kind = 'access' AND pair = ?",
                params![pass.signin, pass.pair],
            )?;
        } else {
            tx.execute(
                "UPDATE passes SET trap = 1 WHERE signin = ? AND pair = ?",
                params![pass.signin, pass.newest],
            )?;
        }
        tx.execute(
            "UPDATE signins SET pair = ?, used = 0, computer_key = coalesce(?, computer_key) WHERE id = ?",
            params![pair, computer_key, pass.signin],
        )?;
        let session = issue(&tx, now, &pass.signin, pass.account, pair)?;
        tx.commit()?;
        Ok(Ok(session))
    }

    /// Checks an access pass. The list is asked each time.
    pub fn enter(&mut self, now: i64, pass: &str) -> Result<std::result::Result<Member, Refusal>> {
        let Some(pass) = shown(&self.0, pass)? else {
            return Ok(Err(Refusal::Unknown));
        };
        if pass.trap {
            end(&self.0, &pass.signin)?;
            return Ok(Err(Refusal::Ended(pass.signin)));
        }
        if pass.kind != "access" || pass.pair != pass.newest || pass.expires <= now || !pass.allowed
        {
            return Ok(Err(Refusal::Unknown));
        }
        if !pass.used {
            let changed = self.0.execute(
                "UPDATE signins SET used = 1 WHERE id = ? AND pair = ?",
                params![pass.signin, pass.pair],
            )?;
            if changed == 0 {
                return Ok(Err(Refusal::Unknown));
            }
        }
        Ok(Ok(Member {
            signin: pass.signin,
            account: pass.account,
            computer_key: pass.computer_key,
        }))
    }

    /// Ends the sign-in of a renewal pass and names it, when there was one. A pass that tells of a
    /// theft ends its sign-in too. A live access pass of another sign-in beside it ends nothing.
    pub fn sign_out(
        &mut self,
        now: i64,
        refresh: &str,
        access: Option<&str>,
    ) -> Result<std::result::Result<Option<String>, Refusal>> {
        let beside = access.map(|a| shown(&self.0, a)).transpose()?.flatten();
        if let Some(trap) = beside.as_ref().filter(|b| b.trap) {
            end(&self.0, &trap.signin)?;
            return Ok(Err(Refusal::Ended(trap.signin.clone())));
        }
        let Some(mine) = shown(&self.0, refresh)?.filter(|p| p.kind == "refresh") else {
            return Ok(Ok(None));
        };
        if beside.is_some_and(|b| b.signin != mine.signin && b.expires > now) {
            return Ok(Err(Refusal::Unknown));
        }
        end(&self.0, &mine.signin)?;
        Ok(if mine.renews(now) {
            Ok(Some(mine.signin))
        } else {
            Err(Refusal::Ended(mine.signin))
        })
    }
}
