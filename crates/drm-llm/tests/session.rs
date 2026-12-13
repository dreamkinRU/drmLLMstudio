use drm_llm::protocol::{Channel, Control, Frame, TerminalState};
use drm_llm::session::Session;
use drm_llm::transcript::{State, TranscriptError};

fn terminal(state: TerminalState, through: u64) -> Frame {
    Frame::Control(Control::Terminal {
        generation_id: 17,
        through_sequence: through,
        state,
    })
}

fn delta(sequence: u64, text: &str) -> Frame {
    Frame::Text {
        generation_id: 17,
        sequence,
        text: text.to_owned(),
    }
}

#[test]
fn positive_cancel_requires_terminal_and_both_real_eofs() {
    let mut session = Session::new(17).unwrap();
    assert_eq!(
        session.cancel(),
        Some(Control::Cancel { generation_id: 17 })
    );
    session.accept(delta(1, "kept")).unwrap();
    session
        .accept(terminal(TerminalState::Cancelled, 1))
        .unwrap();
    assert_eq!(
        session.state(),
        Ok(State::Finished(TerminalState::Cancelled))
    );
    session.eof(Channel::Control);
    assert!(!session.channels_drained());
    session.eof(Channel::Text);
    assert!(session.channels_drained());
    assert_eq!(
        session.finish(),
        Ok((TerminalState::Cancelled, "kept".to_owned()))
    );
}

#[test]
fn cancel_race_keeps_protocol_completion() {
    let mut session = Session::new(17).unwrap();
    assert!(session.cancel().is_some());
    session
        .accept(terminal(TerminalState::Completed, 0))
        .unwrap();
    session.eof(Channel::Text);
    session.eof(Channel::Control);
    assert_eq!(
        session.finish(),
        Ok((TerminalState::Completed, String::new()))
    );
}

#[test]
fn terminal_without_data_eof_fails_closed() {
    let mut session = Session::new(17).unwrap();
    session
        .accept(terminal(TerminalState::Cancelled, 0))
        .unwrap();
    session.eof(Channel::Control);
    assert_eq!(session.finish(), Err(TranscriptError::Terminal));
}

#[test]
fn wrong_generation_is_fatal_despite_subsequent_valid_terminal() {
    let mut session = Session::new(17).unwrap();
    assert_eq!(
        session.accept(Frame::Text {
            generation_id: 18,
            sequence: 1,
            text: "foreign".to_owned(),
        }),
        Err(TranscriptError::Identity)
    );
    assert!(session
        .accept(terminal(TerminalState::Cancelled, 0))
        .is_err());
    session.eof(Channel::Control);
    session.eof(Channel::Text);
    assert!(session.finish().is_err());
}

#[test]
fn writer_failure_invalidates_cancelled_outcome() {
    let mut session = Session::new(17).unwrap();
    session
        .accept(terminal(TerminalState::Cancelled, 0))
        .unwrap();
    session.eof(Channel::Control);
    session.eof(Channel::Text);
    session.transport_failed();
    assert_eq!(session.finish(), Err(TranscriptError::Terminal));
}
