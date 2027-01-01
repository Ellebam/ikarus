use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["spine", "bench"],
    help: "Run the benchmark of the planet on the frozen candidate.",
    on: On::Any,
    flags: &[crate::CWD],
}];

pub fn run(s: &crate::lock::Session) -> crate::Result<serde_json::Value> {
    match (
        &s.settings.benchmark,
        s.settings.profile.performance.as_str(),
    ) {
        (None, "high") => Err("high performance needs benchmark".into()),
        (None, _) | (_, "low") => Ok(serde_json::json!({"bench":"skipped"})),
        (Some(hook), _) => crate::receipt::hook(s, "bench", hook, "benchmark"),
    }
}
