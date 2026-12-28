use drm_llm::protocol::{Frame, TerminalState};
use drm_llm::transcript::Transcript;

// Deterministic pseudo-random lavina of frames, terminals and cancel requests.
// Invariants: sequences strictly increase, terminal is latched at most once,
// cancel never overwrites a terminal outcome, text matches accepted frames.
#[test]
fn transcript_stress_interleaved_frames_terminal_cancel() {
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..200u64 {
        let generation = round + 1;
        let mut t = Transcript::new(generation).unwrap();
        let mut expected = String::new();
        let mut seq = 0u64;
        let mut accepted = 0u64;
        let mut terminal_seen: Option<(u64, TerminalState)> = None;
        let mut cancelled = false;
        for _ in 0..64 {
            match rand() % 4 {
                0 => {
                    seq += 1;
                    let text = format!("r{round}s{seq} ");
                    if t.append(Frame::Text {
                        generation_id: generation,
                        sequence: seq,
                        text: text.clone(),
                    })
                    .is_ok()
                    {
                        expected.push_str(&text);
                        accepted += 1;
                    }
                }
                1 => {
                    let through = seq + (rand() % 2);
                    let state = if rand() % 2 == 0 {
                        TerminalState::Completed
                    } else {
                        TerminalState::Cancelled
                    };
                    if t.terminal(generation, through, state).is_ok() && terminal_seen.is_none() {
                        terminal_seen = Some((through, state));
                    }
                }
                2 => {
                    if t.request_cancel() {
                        cancelled = true;
                    }
                }
                _ => {
                    // Foreign identity must always be rejected.
                    assert!(t
                        .append(Frame::Text {
                            generation_id: generation + 1000,
                            sequence: 1,
                            text: "x".into(),
                        })
                        .is_err());
                }
            }
        }
        assert_eq!(t.text(), expected);
        assert_eq!(t.through(), accepted);
        if let Some((through, state)) = terminal_seen {
            let expected_state = if through == t.through() {
                drm_llm::transcript::State::Finished(state)
            } else {
                drm_llm::transcript::State::Draining
            };
            assert_eq!(t.state(), expected_state);
        }
        // Cancel after a terminal must be refused; before terminal it latches.
        if terminal_seen.is_some() {
            assert!(!t.request_cancel());
        } else {
            assert_eq!(t.request_cancel(), !cancelled);
        }
    }
}
