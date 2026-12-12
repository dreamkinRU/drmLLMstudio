//! Protocol session state, independent of OS launch and process ownership.
use crate::protocol::{Control, Frame};
use crate::transcript::{State, Transcript, TranscriptError};

pub struct Session {
    generation: u64,
    transcript: Transcript,
    failed: bool,
    control_eof: bool,
    text_eof: bool,
}

impl Session {
    pub fn new(generation: u64) -> Result<Self, TranscriptError> {
        Ok(Self {
            generation,
            transcript: Transcript::new(generation)?,
            failed: false,
            control_eof: false,
            text_eof: false,
        })
    }

    /// Any invalid incoming frame permanently invalidates this session.
    pub fn accept(&mut self, frame: Frame) -> Result<(), TranscriptError> {
        if self.failed
            || match &frame {
                Frame::Control(_) => self.control_eof,
                Frame::Text { .. } => self.text_eof,
            }
        {
            self.failed = true;
            return Err(TranscriptError::Terminal);
        }
        let result = match frame {
            Frame::Control(control) => self.transcript.accept_terminal(control),
            text => self.transcript.append(text),
        };
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    /// A cancel intent is not evidence of delivery or completion.
    pub fn cancel(&mut self) -> Option<Control> {
        if self.failed || !self.transcript.request_cancel() {
            return None;
        }
        Some(Control::Cancel {
            generation_id: self.generation,
        })
    }

    pub fn state(&self) -> Result<State, TranscriptError> {
        if self.failed {
            Err(TranscriptError::Terminal)
        } else {
            Ok(self.transcript.state())
        }
    }

    /// Record actual EOF from the channel reader, not process exit.
    pub fn eof(&mut self, channel: crate::protocol::Channel) {
        match channel {
            crate::protocol::Channel::Control => self.control_eof = true,
            crate::protocol::Channel::Text => self.text_eof = true,
        }
    }

    pub fn channels_drained(&self) -> bool {
        self.control_eof && self.text_eof
    }

    pub fn transport_failed(&mut self) {
        self.failed = true;
    }

    /// Process exit alone cannot establish successful generation.
    pub fn finish(self) -> Result<(crate::protocol::TerminalState, String), TranscriptError> {
        if !self.control_eof || !self.text_eof {
            return Err(TranscriptError::Terminal);
        }
        match self.state()? {
            State::Finished(state) => Ok((state, self.transcript.text().to_owned())),
            _ => Err(TranscriptError::Terminal),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::TerminalState;

    fn text(id: u64, sequence: u64) -> Frame {
        Frame::Text {
            generation_id: id,
            sequence,
            text: "hello".into(),
        }
    }

    fn terminal() -> Frame {
        Frame::Control(Control::Terminal {
            generation_id: 1,
            through_sequence: 1,
            state: TerminalState::Completed,
        })
    }

    #[test]
    fn foreign_generation_poisoned() {
        let mut s = Session::new(1).unwrap();
        assert_eq!(s.accept(text(2, 1)), Err(TranscriptError::Identity));
        assert!(s.accept(text(1, 1)).is_err());
        assert!(s.cancel().is_none());
        assert!(s.finish().is_err());
    }

    #[test]
    fn premature_eof_rejected() {
        let mut s = Session::new(1).unwrap();
        s.accept(terminal()).unwrap();
        assert_eq!(s.state(), Ok(State::Draining));
        assert!(s.finish().is_err());
    }

    #[test]
    fn cancel_does_not_replace_confirmed_completion() {
        let mut s = Session::new(1).unwrap();
        assert_eq!(s.cancel(), Some(Control::Cancel { generation_id: 1 }));
        assert_eq!(s.cancel(), None);
        s.accept(terminal()).unwrap();
        s.accept(text(1, 1)).unwrap();
        s.eof(crate::protocol::Channel::Control);
        s.eof(crate::protocol::Channel::Text);
        assert_eq!(s.finish(), Ok((TerminalState::Completed, "hello".into())));
    }

    #[test]
    fn one_eof_is_not_completion() {
        let mut s = Session::new(1).unwrap();
        s.accept(terminal()).unwrap();
        s.accept(text(1, 1)).unwrap();
        s.eof(crate::protocol::Channel::Control);
        assert!(s.finish().is_err());
    }

    #[test]
    fn frame_after_eof_poisoned() {
        let mut s = Session::new(1).unwrap();
        s.eof(crate::protocol::Channel::Text);
        assert!(s.accept(text(1, 1)).is_err());
        assert!(s.state().is_err());
    }

    #[test]
    fn transport_failure_overrides_uncommitted_terminal() {
        let mut s = Session::new(1).unwrap();
        s.accept(terminal()).unwrap();
        s.accept(text(1, 1)).unwrap();
        s.eof(crate::protocol::Channel::Control);
        s.eof(crate::protocol::Channel::Text);
        s.transport_failed();
        assert!(s.finish().is_err());
    }

    #[test]
    fn duplicate_text_invalidates_session() {
        let mut s = Session::new(1).unwrap();
        s.accept(text(1, 1)).unwrap();
        assert_eq!(s.accept(text(1, 1)), Err(TranscriptError::Sequence));
        assert!(s.finish().is_err());
    }
}
