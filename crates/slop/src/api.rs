use slop_cellar::api as cellar;
use slop_core::api::{Command, doctor::Check, units::Unit};
use slop_policy::api as policy;
use slop_secrets::api as secrets;
use slop_serve::api as serve;
use slop_session::api as session;
use slop_setup::api as setup;
use slop_spine::api as spine;
use slop_tools::api as tools;
use slop_transcripts::api as transcripts;

type Module = (
    &'static [&'static [Command]],
    &'static [Check],
    &'static [Unit],
);

pub const MODULES: &[Module] = &[
    (crate::list::COMMANDS, &[], &[]),
    (session::COMMANDS, session::CHECKS, session::UNITS),
    (spine::COMMANDS, spine::CHECKS, spine::UNITS),
    (policy::COMMANDS, policy::CHECKS, policy::UNITS),
    (secrets::COMMANDS, secrets::CHECKS, secrets::UNITS),
    (cellar::COMMANDS, cellar::CHECKS, cellar::UNITS),
    (setup::COMMANDS, setup::CHECKS, setup::UNITS),
    (serve::COMMANDS, serve::CHECKS, serve::UNITS),
    (tools::COMMANDS, tools::CHECKS, tools::UNITS),
    (
        transcripts::COMMANDS,
        transcripts::CHECKS,
        transcripts::UNITS,
    ),
];
#[test]
fn shared_interfaces_refuse_without_a_service() {
    use slop_core::api::boardwire::{AgentReply, AgentRequest};
    assert_eq!(policy::wrapped_command(&[], None), policy::Decision::Deny);
    assert!(tools::run_action("disabled", &[], slop_session::api::approval).is_err());
    // Check the shared interface without contacting a configured board.
    type Board = fn(&AgentRequest) -> Result<AgentReply, slop_core::api::Unavailable>;
    let _: [Board; 2] = [session::board, serve::board];
}
