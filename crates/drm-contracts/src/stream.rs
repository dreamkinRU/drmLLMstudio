//! T-STREAM support: per-generation stream watermark with epoch binding.
//! Classification only; replay authorization and storage watermarking belong to CHAT-01/drm-storage.
use crate::{classify_delta, ContractError, DeltaDisposition, GenerationState, Sequence};

/// Tracks one generation stream: current epoch plus the highest accepted sequence.
/// Terminal states lock the tracker; a new epoch forces a resync reset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StreamTracker {
    epoch: String,
    seen: Sequence,
    terminal: Option<GenerationState>,
}

impl StreamTracker {
    pub fn new(epoch: impl Into<String>) -> Self {
        Self {
            epoch: epoch.into(),
            seen: Sequence::ZERO,
            terminal: None,
        }
    }

    pub fn epoch(&self) -> &str {
        &self.epoch
    }

    pub fn seen(&self) -> Sequence {
        self.seen
    }

    pub fn is_terminal(&self) -> bool {
        self.terminal.is_some()
    }

    /// Classify an incoming delta. A different epoch is a resync: the watermark
    /// resets and the new epoch becomes current. Deltas after a terminal state
    /// are rejected, never silently accepted.
    pub fn observe(
        &mut self,
        epoch: &str,
        incoming: Sequence,
    ) -> Result<DeltaDisposition, ContractError> {
        if self.terminal.is_some() {
            return Err(ContractError::InvalidTransition);
        }
        let epoch_changed = epoch != self.epoch;
        if epoch_changed
            && (epoch.is_empty() || epoch.len() > 128 || epoch.chars().any(char::is_control))
        {
            return Err(ContractError::InvalidSequence);
        }
        let seen = if epoch_changed {
            Sequence::ZERO
        } else {
            self.seen
        };
        let disposition = classify_delta(seen, incoming)?;
        if epoch_changed {
            self.epoch = epoch.to_owned();
            self.seen = seen;
        }
        if disposition == DeltaDisposition::Append {
            self.seen = incoming;
        }
        Ok(disposition)
    }

    /// Lock the stream in a terminal state. Only durable end states are accepted.
    pub fn finish(&mut self, state: GenerationState) -> Result<(), ContractError> {
        if matches!(
            state,
            GenerationState::Completed
                | GenerationState::Cancelled
                | GenerationState::Failed
                | GenerationState::Interrupted
        ) {
            self.terminal = Some(state);
            Ok(())
        } else {
            Err(ContractError::InvalidTransition)
        }
    }
}
