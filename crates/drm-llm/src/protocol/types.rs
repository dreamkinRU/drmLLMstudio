use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    Control,
    Text,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Tokenize,
    Load,
    Generate,
    Cancel,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Hello {
        min_version: u16,
        max_version: u16,
    },
    HelloAck {
        version: u16,
        build_id: String,
        capabilities: Vec<Capability>,
    },
    Load {
        request_id: u64,
        artifact_id: String,
    },
    Unload {
        request_id: u64,
    },
    Generate {
        generation_id: u64,
        prompt: String,
        max_new_tokens: u32,
    },
    Cancel {
        generation_id: u64,
    },
    Ack {
        request_id: u64,
    },
    Terminal {
        generation_id: u64,
        through_sequence: u64,
        state: TerminalState,
    },
    Error {
        request_id: u64,
        code: String,
        message: String,
    },
    Shutdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalState {
    Completed,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Frame {
    Control(Control),
    Text {
        generation_id: u64,
        sequence: u64,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    Io,
    Truncated,
    InvalidHeader,
    UnsupportedVersion,
    WrongChannel,
    InvalidLength,
    InvalidControl,
    InvalidUtf8,
    InvalidIdentity,
    Negotiation,
}

pub(crate) fn io_error(error: io::Error) -> ProtocolError {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        ProtocolError::Truncated
    } else {
        ProtocolError::Io
    }
}

pub(crate) fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

pub(crate) fn valid_control(control: &Control) -> bool {
    match control {
        Control::Hello {
            min_version,
            max_version,
        } => *min_version > 0 && min_version <= max_version,
        Control::HelloAck {
            version,
            build_id,
            capabilities,
        } => {
            *version > 0
                && id(build_id)
                && capabilities.len() <= 4
                && capabilities
                    .iter()
                    .enumerate()
                    .all(|(i, value)| !capabilities[..i].contains(value))
        }
        Control::Load {
            request_id,
            artifact_id,
        } => *request_id != 0 && id(artifact_id),
        Control::Unload { request_id } | Control::Ack { request_id } => *request_id != 0,
        Control::Generate {
            generation_id,
            prompt,
            max_new_tokens,
        } => {
            *generation_id != 0
                && !prompt.is_empty()
                && prompt.len() <= 128 * 1024
                && (1..=32768).contains(max_new_tokens)
        }
        Control::Cancel { generation_id } | Control::Terminal { generation_id, .. } => {
            *generation_id != 0
        }
        Control::Error {
            request_id,
            code,
            message,
        } => *request_id != 0 && id(code) && message.len() <= 4096,
        Control::Shutdown => true,
    }
}
