pub mod api;
pub mod app;
pub mod boardwire;
pub mod config;
pub mod doctor;
pub mod envelope;
pub mod hex;
pub mod hosts;
pub mod ledger;
pub mod lock;
pub mod names;
pub mod paths;
pub mod planets;
pub mod process;
pub mod release;
pub mod state;
pub mod units;
pub mod validate;

/// The computers that a command works on.
#[derive(Clone, Copy, PartialEq)]
pub enum On {
    Any,
    Linux,
}

/// The name of an option, how many values it takes and its sentence of help.
pub type Flag = (&'static str, usize, &'static str);

/// Old words that still work beside the one used now, as the group or command they stand in, the old and the new word.
/// Settings files and installed services hold them, so they stay unless `GOING` names them.
pub const OLD: &[(&[&str], &str, &str)] = &[
    (&[], "cellar", "mainframe"),
    (&[], "bloom", "hologram"),
    (&["doctor"], "--cellar", "--mainframe"),
    (&["meter", "usage"], "--client", "--tool"),
    (&[], "browser", "login"),
];

/// Old groups that go at some time, with the release that came before the new word. Each use names the new word.
pub const GOING: &[(&str, &str)] = &[("browser", "2.0.0")];

/// One command. The program runs, explains and lists its commands from these tables alone.
pub struct Command {
    pub path: &'static [&'static str],
    pub help: &'static str,
    pub on: On,
    pub flags: &'static [Flag],
}
