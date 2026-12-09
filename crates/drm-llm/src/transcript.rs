//! Candidate bounded generation accumulator for independently delivered control
//! and text streams. Protocol v2 carries the required terminal watermark.
use crate::protocol::{Control, Frame, TerminalState, MAX_TEXT_BYTES};

const MAX_GENERATION_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TranscriptError {
    Identity,
    Sequence,
    Limit,
    Terminal,
    WrongChannel,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Running,
    Cancelling,
    Draining,
    Finished(TerminalState),
}

pub struct Transcript {
    generation: u64,
    through: u64,
    text: String,
    cancel: bool,
    terminal: Option<(u64, TerminalState)>,
}

impl Transcript {
    pub fn new(generation: u64) -> Result<Self, TranscriptError> {
        if generation == 0 {
            return Err(TranscriptError::Identity);
        }
        Ok(Self {
            generation,
            through: 0,
            text: String::new(),
            cancel: false,
            terminal: None,
        })
    }

    pub fn state(&self) -> State {
        match self.terminal {
            Some((seq, state)) if seq == self.through => State::Finished(state),
            Some(_) => State::Draining,
            None if self.cancel => State::Cancelling,
            None => State::Running,
        }
    }

    pub fn request_cancel(&mut self) -> bool {
        if self.cancel || self.terminal.is_some() {
            return false;
        }
        self.cancel = true;
        true
    }

    pub fn append(&mut self, frame: Frame) -> Result<(), TranscriptError> {
        let Frame::Text {
            generation_id,
            sequence,
            text,
        } = frame
        else {
            return Err(TranscriptError::WrongChannel);
        };
        if generation_id != self.generation {
            return Err(TranscriptError::Identity);
        }
        if self.terminal.is_some_and(|(seq, _)| sequence > seq) {
            return Err(TranscriptError::Terminal);
        }
        if self.through.checked_add(1) != Some(sequence) {
            return Err(TranscriptError::Sequence);
        }
        if text.is_empty()
            || text.len() > MAX_TEXT_BYTES
            || self
                .text
                .len()
                .checked_add(text.len())
                .is_none_or(|len| len > MAX_GENERATION_BYTES)
        {
            return Err(TranscriptError::Limit);
        }
        self.text.push_str(&text);
        self.through = sequence;
        Ok(())
    }

    /// May arrive before its final text frames. Completion is not observable
    /// until the exact watermark is present. A cancellation request can race
    /// with real successful completion and must not overwrite the outcome.
    pub fn terminal(
        &mut self,
        generation: u64,
        through: u64,
        state: TerminalState,
    ) -> Result<(), TranscriptError> {
        if generation != self.generation {
            return Err(TranscriptError::Identity);
        }
        if self.terminal.is_some() || through < self.through {
            return Err(TranscriptError::Terminal);
        }
        self.terminal = Some((through, state));
        Ok(())
    }

    pub fn accept_terminal(&mut self, control: Control) -> Result<(), TranscriptError> {
        match control {
            Control::Terminal {
                generation_id,
                through_sequence,
                state,
            } => self.terminal(generation_id, through_sequence, state),
            _ => Err(TranscriptError::WrongChannel),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn through(&self) -> u64 {
        self.through
    }
}
