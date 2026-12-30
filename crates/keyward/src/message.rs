//! What the command says to the service and what comes back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::Level;
use keyward_plugin::{Settings, Value};

#[derive(Serialize, Deserialize)]
pub enum Message {
    Add {
        name: String,
        area: Option<String>,
        value: Value,
    },
    Remove {
        name: String,
    },
    Restore {
        name: String,
    },
    Allow {
        name: String,
        plugin: String,
        change: bool,
        settings: Settings,
    },
    HandOut {
        name: String,
    },
    Deny {
        name: String,
    },
    Level {
        area: String,
        level: Level,
    },
    Grant {
        areas: Vec<String>,
        level: Level,
        seconds: u64,
    },
    Learn {
        area: String,
        seconds: u64,
    },
    Keep {
        name: String,
    },
    Answer {
        number: u64,
        yes: bool,
    },
    Ask {
        areas: Vec<String>,
        level: Level,
        seconds: u64,
        reason: String,
    },
    End {
        area: String,
    },
    Status,
    Review {
        area: String,
    },
    Log,
    /// Says which program runs, so that an update can check itself.
    Version,
    /// Look at the plugins again and end this one where it runs. The answer names those that work.
    Reload {
        name: String,
    },
    /// Which programs and subcommands a learning record may name.
    Programs,
    /// Hand out values for one program.
    Run {
        names: Vec<String>,
        program: String,
        subcommand: Option<String>,
    },
    /// The rest of this connection belongs to the plugin.
    Open {
        name: String,
        plugin: String,
        token: String,
    },
}

#[derive(Default, Serialize, Deserialize)]
pub struct Reply {
    pub lines: Vec<String>,
    pub values: BTreeMap<String, Value>,
    pub programs: BTreeMap<String, Vec<String>>,
}

pub type Answer = Result<Reply, String>;
