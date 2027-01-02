// Who owns a word behind `ikarus`. A test in crates/slop-core/src/app/words.rs holds this list against the one of our program.
export const WORDS = {
  "ours": ["action", "authenticator", "bloom", "board", "candidate", "cellar", "check", "ci", "claims", "codex-plugin", "collect", "commands", "config", "deliver", "dispatch", "doctor", "flow", "fork", "help", "hologram", "hook", "improve", "install", "kickoff", "launch", "login", "mail", "mainframe", "meter", "node", "onboard", "op", "opencode", "plots", "prompt", "quality", "receive", "redispatch", "remote-stdio", "render", "review", "slot", "spine", "spine-timing", "update", "worker"],
  "shared": {
    "account": ["status", "stop"],
    "serve": ["board", "board-notify", "board-request", "grove", "holodeck", "ikarus"],
    "workspace": ["check", "forget", "occupants", "remove", "repository"]
  },
  "short": {
    "mail": ["orchestration ", ["check", "inbox", "reply"]],
    "worker": ["orchestration worker-", ["abandon", "keep-open", "list", "read", "release", "retain", "show", "start", "stop"]]
  }
}
