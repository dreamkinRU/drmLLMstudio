//! Protocol session state, independent of OS launch and process ownership.
use crate::protocol::{Control, Frame, GenerationGate, ProtocolError};
use crate::transcript::{State, Transcript, TranscriptError};

pub struct Session {
    generation: u64,
    transcript: Transcript,
    gate: Option<GenerationGate>,
    failed: bool,
    control_eof: bool,
    text_eof: bool,
}

impl Session {
    pub fn new(generation: u64) -> Result<Self, TranscriptError> {
        Ok(Self {
            generation,
            transcript: Transcript::new(generation)?,
            gate: None,
            failed: false,
            control_eof: false,
            text_eof: false,
        })
    }

    /// Install trusted launch expectations before accepting any worker output.
    /// Existing standalone transcript tests can use Session::new without a gate.
    pub fn configure_generation(
        &mut self,
        expected_build: String,
        prompt: String,
    ) -> Result<Control, ProtocolError> {
        if self.gate.is_some()
            || self.failed
            || self.control_eof
            || self.text_eof
            || !matches!(self.transcript.state(), State::Running)
        {
            return Err(ProtocolError::Negotiation);
        }
        let gate = GenerationGate::new(expected_build, prompt, self.generation)?;
        let hello = gate.hello();
        self.gate = Some(gate);
        Ok(hello)
    }

    pub fn negotiated(&self) -> bool {
        !self.failed
            && !self.control_eof
            && !self.text_eof
            && matches!(self.transcript.state(), State::Running)
            && self
                .gate
                .as_ref()
                .is_some_and(GenerationGate::is_negotiated)
    }

    pub fn dispatch_generation(
        &mut self,
        prompt: &str,
        max_new_tokens: u32,
    ) -> Result<Control, ProtocolError> {
        if self.failed
            || self.control_eof
            || self.text_eof
            || !matches!(self.transcript.state(), State::Running)
        {
            return Err(ProtocolError::Negotiation);
        }
        self.gate
            .as_mut()
            .ok_or(ProtocolError::Negotiation)?
            .generate(prompt, max_new_tokens)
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
            Frame::Control(control @ Control::HelloAck { .. }) => match self.gate.as_mut() {
                Some(gate) => gate
                    .accept_ack(&control)
                    .map_err(|_| TranscriptError::Terminal),
                None => Err(TranscriptError::Terminal),
            },
            Frame::Control(control) => {
                if self.gate.as_ref().is_some_and(|gate| !gate.is_dispatched()) {
                    Err(TranscriptError::Terminal)
                } else {
                    self.transcript.accept_terminal(control)
                }
            }
            text => {
                if self.gate.as_ref().is_some_and(|gate| !gate.is_dispatched()) {
                    Err(TranscriptError::Terminal)
                } else {
                    self.transcript.append(text)
                }
            }
        };
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    /// A cancel intent is not evidence of delivery or completion.
    pub fn cancel(&mut self) -> Option<Control> {
        if let Some(gate) = &mut self.gate {
            gate.cancel();
        }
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

/// Nonblocking bounded polling of the existing binary pipe adapters.
pub fn poll_transport(
    session: &mut Session,
    incoming: &crate::protocol::IncomingChannels,
    outgoing: &crate::protocol::OutgoingControl,
) -> Result<(), TranscriptError> {
    use std::sync::mpsc::TryRecvError;
    poll_incoming(session, incoming)?;
    for _ in 0..8 {
        match outgoing.results.try_recv() {
            Ok(Ok(())) => {}
            Err(TryRecvError::Empty) => break,
            _ => {
                session.transport_failed();
                return Err(TranscriptError::Terminal);
            }
        }
    }
    Ok(())
}

/// Consume queued frames after the worker exits, preserving DRMF ordering
/// until both reader threads have terminated and their queues are empty.
pub fn poll_incoming(
    session: &mut Session,
    incoming: &crate::protocol::IncomingChannels,
) -> Result<(), TranscriptError> {
    use crate::protocol::Channel;
    use std::sync::mpsc::TryRecvError;
    for (channel, receiver) in [
        (Channel::Control, &incoming.control),
        (Channel::Text, &incoming.text),
    ] {
        for _ in 0..8 {
            match receiver.try_recv() {
                Ok(Ok(Some(frame))) => session.accept(frame)?,
                Ok(Ok(None)) => {
                    session.eof(channel);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected)
                    if match channel {
                        Channel::Control => session.control_eof,
                        Channel::Text => session.text_eof,
                    } =>
                {
                    break;
                }
                _ => {
                    session.transport_failed();
                    return Err(TranscriptError::Terminal);
                }
            }
        }
    }
    Ok(())
}

pub fn request_transport_cancel(
    session: &mut Session,
    outgoing: &crate::protocol::OutgoingControl,
) -> Result<(), TranscriptError> {
    if let Some(Control::Cancel { generation_id }) = session.cancel() {
        if outgoing.request_cancel(generation_id).is_err() {
            session.transport_failed();
            return Err(TranscriptError::Terminal);
        }
    }
    Ok(())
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
    fn negotiated_generation_cancel_revokes_dispatch() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        assert_eq!(
            s.configure_generation("build".into(), "prompt".into())
                .unwrap(),
            Control::Hello {
                min_version: VERSION,
                max_version: VERSION
            }
        );
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        s.cancel();
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn wrong_build_poisoned_before_generation() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("trusted".into(), "prompt".into())
            .unwrap();
        assert_eq!(
            s.accept(Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "impostor".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            })),
            Err(TranscriptError::Terminal)
        );
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn eof_revokes_dispatch() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("build".into(), "prompt".into())
            .unwrap();
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        s.eof(crate::protocol::Channel::Control);
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn cancel_before_hello_revokes_entire_session() {
        let mut s = Session::new(1).unwrap();
        assert_eq!(s.cancel(), Some(Control::Cancel { generation_id: 1 }));
        assert_eq!(
            s.configure_generation("build".into(), "prompt".into()),
            Err(ProtocolError::Negotiation)
        );
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn worker_output_before_generate_poisoned() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("build".into(), "prompt".into())
            .unwrap();
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        assert_eq!(s.accept(text(1, 1)), Err(TranscriptError::Terminal));
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn worker_terminal_before_generate_poisoned() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("build".into(), "prompt".into())
            .unwrap();
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        assert_eq!(s.accept(terminal()), Err(TranscriptError::Terminal));
    }

    #[test]
    fn terminal_then_text_requires_both_eofs_for_completion() {
        use crate::protocol::{Capability, Channel, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("trusted".into(), "prompt".into())
            .unwrap();
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "trusted".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        assert!(matches!(
            s.dispatch_generation("prompt", 8),
            Ok(Control::Generate {
                generation_id: 1,
                ..
            })
        ));
        s.accept(terminal()).unwrap();
        assert_eq!(s.state(), Ok(State::Draining));
        s.accept(text(1, 1)).unwrap();
        assert_eq!(s.state(), Ok(State::Finished(TerminalState::Completed)));
        s.eof(Channel::Control);
        assert!(!s.channels_drained());
        s.eof(Channel::Text);
        assert_eq!(s.finish(), Ok((TerminalState::Completed, "hello".into())));
    }

    #[test]
    fn one_successful_generation_dispatch_only() {
        use crate::protocol::{Capability, VERSION};
        let mut s = Session::new(1).unwrap();
        s.configure_generation("build".into(), "prompt".into())
            .unwrap();
        s.accept(Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        }))
        .unwrap();
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Ok(Control::Generate {
                generation_id: 1,
                prompt: "prompt".into(),
                max_new_tokens: 8,
            })
        );
        assert_eq!(
            s.dispatch_generation("prompt", 8),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn duplicate_text_invalidates_session() {
        let mut s = Session::new(1).unwrap();
        s.accept(text(1, 1)).unwrap();
        assert_eq!(s.accept(text(1, 1)), Err(TranscriptError::Sequence));
        assert!(s.finish().is_err());
    }
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use crate::protocol::{write_frame, Channel, IncomingChannels, OutgoingControl, TerminalState};
    use std::io::{self, Cursor};
    use std::time::{Duration, Instant};

    #[test]
    fn transport_drains_terminal_and_text() {
        let mut control = Vec::new();
        let mut text = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::Terminal {
                generation_id: 1,
                through_sequence: 1,
                state: TerminalState::Cancelled,
            }),
        )
        .unwrap();
        write_frame(
            &mut text,
            Channel::Text,
            &Frame::Text {
                generation_id: 1,
                sequence: 1,
                text: "partial".into(),
            },
        )
        .unwrap();
        let incoming = IncomingChannels::start(Cursor::new(control), Cursor::new(text));
        let outgoing = OutgoingControl::start(io::sink());
        let mut session = Session::new(1).unwrap();
        request_transport_cancel(&mut session, &outgoing).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.channels_drained() {
            poll_transport(&mut session, &incoming, &outgoing).unwrap();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        for reader in incoming.close() {
            reader.join().unwrap();
        }
        let mut closing = outgoing.close();
        loop {
            match closing.try_join() {
                Ok(result) => {
                    result.unwrap();
                    break;
                }
                Err(pending) => closing = pending,
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(
            session.finish(),
            Ok((TerminalState::Cancelled, "partial".into()))
        );
    }

    #[test]
    fn truncated_transport_poisoned() {
        let incoming = IncomingChannels::start(Cursor::new(vec![1_u8]), io::empty());
        let outgoing = OutgoingControl::start(io::sink());
        let mut session = Session::new(1).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while poll_transport(&mut session, &incoming, &outgoing).is_ok() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(session.finish().is_err());
        for reader in incoming.close() {
            reader.join().unwrap();
        }
    }
}
