use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::num::NonZeroU64;

#[derive(Serialize, Deserialize)]
pub struct AgentRequest {
    pub run: String,
    #[serde(default)]
    pub environment: String,
    #[serde(flatten)]
    pub operation: Operation,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Post {
        question: Box<Question>,
        #[serde(default)]
        plot: String,
    },
    Read {
        number: NonZeroU64,
    },
    Take {
        number: NonZeroU64,
        #[serde(skip_serializing_if = "Option::is_none")]
        expect: Option<Value>,
    },
    Remove {
        number: NonZeroU64,
    },
    Withdraw {
        number: NonZeroU64,
    },
    List,
    /// Shows a change that is too long for the phone. `key` is the hash of the secret that reads the answer.
    ApprovalOpen {
        page: Box<ApprovalPage>,
        key: String,
    },
    /// The board gives an answer once and then forgets the page.
    ApprovalAnswer {
        id: String,
        key: String,
    },
    ApprovalClose {
        id: String,
        key: String,
    },
}

/// The operator approves exactly this page. No operation changes it later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalPage {
    pub form: String,
    pub target: String,
    /// One labelled text for each line, with every invisible sign marked.
    pub text: String,
    /// The SHA-256 of the exact arguments of the command.
    pub command: String,
}
impl ApprovalPage {
    pub const LIMIT: usize = 64 * 1024;
    pub const SECONDS: u64 = 1800;
    pub fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("four texts always become JSON")
    }
    pub fn digest(&self) -> String {
        crate::hex::sha256(self.bytes())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum AgentReply {
    Posted {
        number: NonZeroU64,
        url: String,
    },
    Removed {
        removed: NonZeroU64,
    },
    Listing {
        questions: Vec<PublicQuestion>,
    },
    ApprovalOpened {
        id: String,
        url: String,
    },
    ApprovalAnswer {
        digest: String,
        approved: Option<bool>,
    },
    ApprovalClosed {
        closed: String,
    },
    Question(Box<ReadQuestion>),
    Refused {
        error: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Answered,
    Removed,
}

#[derive(Serialize, Deserialize)]
pub struct ReadQuestion {
    pub answer: Value,
    #[serde(flatten)]
    pub question: PublicQuestion,
}

#[derive(Serialize, Deserialize)]
pub struct PublicQuestion {
    pub number: NonZeroU64,
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<String>,
    #[serde(flatten)]
    pub details: Question,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub title: String,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub recommendation: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<Map<String, Value>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approve_all: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}
