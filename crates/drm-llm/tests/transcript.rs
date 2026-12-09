use drm_llm::protocol::{Frame, TerminalState, MAX_TEXT_BYTES};
use drm_llm::transcript::{State, Transcript, TranscriptError};

fn text(seq: u64, content: &str) -> Frame {
    Frame::Text {
        generation_id: 7,
        sequence: seq,
        text: content.into(),
    }
}

#[test]
fn terminal_waits_for_exact_text_watermark() {
    let mut t = Transcript::new(7).unwrap();
    t.append(text(1, "Привет")).unwrap();
    t.terminal(7, 2, TerminalState::Completed).unwrap();
    assert_eq!(t.state(), State::Draining);
    t.append(text(2, " мир")).unwrap();
    assert_eq!(t.text(), "Привет мир");
    assert_eq!(t.state(), State::Finished(TerminalState::Completed));
    assert_eq!(t.append(text(3, "!")), Err(TranscriptError::Terminal));
    assert_eq!(
        t.terminal(7, 2, TerminalState::Failed),
        Err(TranscriptError::Terminal)
    );
}

#[test]
fn duplicates_gaps_wrong_generation_and_limits_are_rejected() {
    let mut t = Transcript::new(7).unwrap();
    assert_eq!(t.append(text(2, "gap")), Err(TranscriptError::Sequence));
    t.append(text(1, "ok")).unwrap();
    assert_eq!(t.append(text(1, "dup")), Err(TranscriptError::Sequence));
    let frame = Frame::Text {
        generation_id: 8,
        sequence: 2,
        text: "wrong".into(),
    };
    assert_eq!(t.append(frame), Err(TranscriptError::Identity));
    assert_eq!(
        t.append(text(2, &"x".repeat(MAX_TEXT_BYTES + 1))),
        Err(TranscriptError::Limit)
    );
    assert_eq!(t.through(), 1);
    assert_eq!(t.text(), "ok");
}

#[test]
fn cancellation_does_not_invent_terminal_outcome() {
    let mut t = Transcript::new(7).unwrap();
    assert!(t.request_cancel());
    assert_eq!(t.state(), State::Cancelling);
    assert!(!t.request_cancel());
    t.terminal(7, 0, TerminalState::Completed).unwrap();
    assert_eq!(t.state(), State::Finished(TerminalState::Completed));
}
