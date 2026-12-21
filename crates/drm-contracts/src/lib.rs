//! CORE-02 semantic contract candidate; no transport or authorization implementation.
#![forbid(unsafe_code)]

use std::fmt;
use std::str::FromStr;

pub const CONTRACT_VERSION: &str = "0.2";

macro_rules! contract_enum {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
        pub enum $name { $(#[serde(rename = $wire)] #[ts(rename = $wire)] $variant),+ }
        impl $name {
            pub const WIRE_VALUES: &'static [&'static str] = &[$($wire),+];

            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire),+ }
            }
        }
        impl FromStr for $name {
            type Err = ContractError;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value {
                    $($wire => Ok(Self::$variant),)+
                    _ => Err(ContractError::UnknownEnumValue),
                }
            }
        }
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContractError {
    UnsupportedVersion,
    UnknownEnumValue,
    InvalidSequence,
    InvalidWatermark,
    InvalidTransition,
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedVersion => "contract.unsupported_version",
            Self::UnknownEnumValue => "contract.unknown_enum_value",
            Self::InvalidSequence => "contract.invalid_sequence",
            Self::InvalidWatermark => "contract.invalid_watermark",
            Self::InvalidTransition => "contract.invalid_transition",
        })
    }
}

impl std::error::Error for ContractError {}

pub fn validate_version(version: &str) -> Result<(), ContractError> {
    if version == CONTRACT_VERSION {
        Ok(())
    } else {
        Err(ContractError::UnsupportedVersion)
    }
}

contract_enum!(OperationState {
    AwaitingConfirmation => "awaiting_confirmation",
    Rejected => "rejected",
    Accepted => "accepted",
    Queued => "queued",
    Running => "running",
    Cancelling => "cancelling",
    Succeeded => "succeeded",
    Cancelled => "cancelled",
    Failed => "failed",
    OutcomeUnknown => "outcome_unknown",
});

impl OperationState {
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Rejected
                | Self::Succeeded
                | Self::Cancelled
                | Self::Failed
                | Self::OutcomeUnknown
        )
    }

    /// Semantic transition only. This does not grant authorization or perform effects.
    pub fn transition(self, next: Self) -> Result<Self, ContractError> {
        use OperationState::*;
        let allowed = matches!(
            (self, next),
            (AwaitingConfirmation, Accepted | Rejected | Cancelled)
                | (Accepted, Queued | Running | Failed | Cancelled)
                | (Queued, Running | Failed | Cancelled)
                | (Running, Cancelling | Succeeded | Failed | OutcomeUnknown)
                | (Cancelling, Cancelled | Succeeded | Failed | OutcomeUnknown)
        );
        if allowed {
            Ok(next)
        } else {
            Err(ContractError::InvalidTransition)
        }
    }
}

contract_enum!(GenerationState {
    Created => "created",
    Streaming => "streaming",
    Stopping => "stopping",
    Completed => "completed",
    Cancelled => "cancelled",
    Failed => "failed",
    Interrupted => "interrupted",
});

contract_enum!(RetryDisposition {
    Safe => "safe",
    Manual => "manual",
    Forbidden => "forbidden",
    Unknown => "unknown",
});

contract_enum!(CapabilityStatus {
    Supported => "supported",
    Unsupported => "unsupported",
    Unknown => "unknown",
});

contract_enum!(EvidenceStatus {
    Measured => "measured",
    Estimated => "estimated",
    Unknown => "unknown",
    Stale => "stale",
});

/// Exact sequence domain. Decimal strings are used across the JSON/TS boundary.
/// Zero is a valid watermark, but not a delta sequence.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Sequence(u64);

impl Sequence {
    pub const ZERO: Self = Self(0);

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

impl From<u64> for Sequence {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl FromStr for Sequence {
    type Err = ContractError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.is_empty()
            || value.len() > 20
            || (value.len() > 1 && value.starts_with('0'))
            || !value.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(ContractError::InvalidSequence);
        }
        value
            .parse::<u64>()
            .map(Self)
            .map_err(|_| ContractError::InvalidSequence)
    }
}

impl fmt::Display for Sequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Watermarks {
    through: Sequence,
    persisted: Sequence,
}

impl Watermarks {
    pub fn new(through: Sequence, persisted: Sequence) -> Result<Self, ContractError> {
        if persisted > through {
            Err(ContractError::InvalidWatermark)
        } else {
            Ok(Self { through, persisted })
        }
    }

    pub const fn through(self) -> Sequence {
        self.through
    }

    pub const fn persisted(self) -> Sequence {
        self.persisted
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeltaDisposition {
    Append,
    Duplicate,
    ResyncRequired,
}

/// Pure sequence classification for a single generation and already matched epoch.
/// Generation/epoch binding and actual replay authorization belong to CHAT-01.
pub fn classify_delta(
    seen: Sequence,
    incoming: Sequence,
) -> Result<DeltaDisposition, ContractError> {
    if incoming == Sequence::ZERO {
        return Err(ContractError::InvalidSequence);
    }
    if incoming <= seen {
        Ok(DeltaDisposition::Duplicate)
    } else if seen.checked_next() == Some(incoming) {
        Ok(DeltaDisposition::Append)
    } else {
        Ok(DeltaDisposition::ResyncRequired)
    }
}

/// Dependency-free enum-only TS generator spike. Not a complete DTO generator.
/// The accepted Rust→TS serialization library remains a separate compatibility decision.
pub fn typescript_enums() -> String {
    fn union(out: &mut String, name: &str, values: &[&str]) {
        out.push_str("export type ");
        out.push_str(name);
        out.push_str(" = ");
        for (index, value) in values.iter().enumerate() {
            if index != 0 {
                out.push_str(" | ");
            }
            out.push('"');
            out.push_str(value);
            out.push('"');
        }
        out.push_str(";\n");
    }
    let mut out = String::from("// Generated enum projection from drm-contracts; do not edit.\n");
    out.push_str("export const CONTRACT_VERSION = \"");
    out.push_str(CONTRACT_VERSION);
    out.push_str("\" as const;\n");
    union(&mut out, "OperationState", OperationState::WIRE_VALUES);
    union(&mut out, "GenerationState", GenerationState::WIRE_VALUES);
    union(&mut out, "RetryDisposition", RetryDisposition::WIRE_VALUES);
    union(&mut out, "CapabilityStatus", CapabilityStatus::WIRE_VALUES);
    union(&mut out, "EvidenceStatus", EvidenceStatus::WIRE_VALUES);
    out
}

pub mod dto;
#[cfg(test)]
mod fixtures;
pub mod stream;

impl serde::Serialize for Sequence {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> serde::Deserialize<'de> for Sequence {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = <String as serde::Deserialize>::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod sequence_conversion_tests {
    use super::Sequence;

    #[test]
    fn preserves_full_wire_range() {
        for value in [0, 1, u64::MAX - 1, u64::MAX] {
            let sequence = Sequence::from(value);
            assert_eq!(sequence.get(), value);
            assert_eq!(sequence.to_string().parse::<Sequence>().unwrap(), sequence);
        }
        assert_eq!(Sequence::from(u64::MAX).checked_next(), None);
    }
}
