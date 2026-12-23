use drm_llm::local_wire::{
    assistant_context, receive, send, thinking_budget, Event, Request, ResponseMode, Turn,
    TurnGate, MAX_FRAME, MAX_HISTORY, MAX_PROMPT_BYTES, THINKING_BUDGET_DIVISOR, VERSION,
};

fn generate(id: u64, response_mode: ResponseMode) -> Request {
    Request::Generate {
        id,
        prompt: "question".into(),
        history: vec![Turn {
            user: "earlier".into(),
            assistant: "answer".into(),
        }],
        response_mode,
        system_prompt: None,
        sampling: None,
    }
}

fn round_trip<
    T: serde::Serialize + for<'de> serde::Deserialize<'de> + PartialEq + std::fmt::Debug,
>(
    value: &T,
) -> T {
    let mut bytes = Vec::new();
    send(&mut bytes, value).unwrap();
    let decoded = receive::<T>(&mut bytes.as_slice()).unwrap();
    assert_eq!(decoded.as_ref(), Some(value));
    decoded.unwrap()
}

#[test]
fn early_and_empty_final_fail_closed_on_the_wire() {
    assert_eq!(VERSION, 2);
    let mut gate = TurnGate::new(9).unwrap();
    assert!(gate.terminal(9, 0).is_err());
    assert!(gate.terminal(9, 1).is_err());
    let empty_final = Event::Terminal {
        id: 9,
        through: 0,
        error: Some("Model returned no text".into()),
    };
    assert_eq!(round_trip(&empty_final), empty_final);
    gate.delta(9, 1, "partial").unwrap();
    assert!(gate.terminal(9, 0).is_err());
    assert!(gate.terminal(9, 2).is_err());
    gate.terminal(9, 1).unwrap();
}

#[test]
fn token_limit_reasoning_only_preserves_raw_and_skips_history() {
    let raw = format!("<think>{}", "reasoning ".repeat(512));
    assert_eq!(assistant_context(&raw), None);
    assert_eq!(assistant_context("<think>reasoning</think>"), None);
    assert_eq!(assistant_context("<think>reasoning</think>  \n"), None);
    assert_eq!(
        assistant_context("<think>reasoning</think> final answer"),
        Some("final answer")
    );
    let mut bytes = Vec::new();
    send(&mut bytes, &generate(3, ResponseMode::ModelDefault)).unwrap();
    let mut seq = 0u64;
    for chunk in raw.as_bytes().chunks(4096) {
        seq += 1;
        let event = Event::Delta {
            id: 3,
            seq,
            text: String::from_utf8(chunk.to_vec()).unwrap(),
        };
        send(&mut bytes, &event).unwrap();
    }
    let terminal = Event::Terminal {
        id: 3,
        through: seq,
        error: None,
    };
    send(&mut bytes, &terminal).unwrap();
    let mut reader = bytes.as_slice();
    let request = receive::<Request>(&mut reader).unwrap().unwrap();
    assert!(request.valid());
    let mut gate = TurnGate::new(3).unwrap();
    let mut replayed = String::new();
    loop {
        match receive::<Event>(&mut reader).unwrap() {
            Some(Event::Delta { id, seq, text }) => {
                gate.delta(id, seq, &text).unwrap();
                replayed.push_str(&text);
            }
            Some(Event::Terminal { id, through, error }) => {
                gate.terminal(id, through).unwrap();
                assert_eq!(error, None);
                break;
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
    assert_eq!(replayed, raw);
    assert_eq!(assistant_context(&replayed), None);
    let mut request = generate(4, ResponseMode::ModelDefault);
    let Request::Generate { history, .. } = &mut request;
    history.push(Turn {
        user: "q".into(),
        assistant: String::new(),
    });
    assert!(!request.valid());
}

#[test]
fn response_mode_negotiation_is_explicit_and_fail_closed() {
    let legacy = r#"{"type":"generate","id":1,"prompt":"hi","history":[]}"#;
    let parsed: Request = serde_json::from_str(legacy).unwrap();
    assert!(matches!(
        parsed,
        Request::Generate {
            response_mode: ResponseMode::ModelDefault,
            ..
        }
    ));
    for (wire, mode) in [
        ("model_default", ResponseMode::ModelDefault),
        ("fast", ResponseMode::Fast),
    ] {
        let json = format!(
            r#"{{"type":"generate","id":2,"prompt":"hi","history":[],"response_mode":"{wire}"}}"#
        );
        let parsed: Request = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed,
            Request::Generate {
                id: 2,
                prompt: "hi".into(),
                history: vec![],
                response_mode: mode,
                system_prompt: None,
                sampling: None,
            }
        );
        assert!(parsed.valid());
        assert_eq!(round_trip(&parsed), parsed);
    }
    let unknown_mode =
        r#"{"type":"generate","id":2,"prompt":"hi","history":[],"response_mode":"turbo"}"#;
    assert!(serde_json::from_str::<Request>(unknown_mode).is_err());
    let thinking_budget = r#"{"type":"generate","id":2,"prompt":"hi","history":[],"response_mode":"fast","thinking_budget":512}"#;
    assert!(serde_json::from_str::<Request>(thinking_budget).is_err());
    let mut raw = Vec::new();
    raw.extend_from_slice(&(unknown_mode.len() as u32).to_le_bytes());
    raw.extend_from_slice(unknown_mode.as_bytes());
    assert!(receive::<Request>(&mut raw.as_slice()).is_err());
}

#[test]
fn bounded_continuation_caps_history_prompt_and_output_bytes() {
    let turn = || Turn {
        user: "u".repeat(16),
        assistant: "a".repeat(16),
    };
    let mut request = generate(5, ResponseMode::Fast);
    let Request::Generate { history, .. } = &mut request;
    *history = (0..MAX_HISTORY).map(|_| turn()).collect();
    assert!(request.valid());
    let Request::Generate { history, .. } = &mut request;
    history.push(turn());
    assert!(!request.valid());
    let mut request = generate(5, ResponseMode::Fast);
    let Request::Generate {
        prompt, history, ..
    } = &mut request;
    *history = vec![];
    *prompt = "p".repeat(MAX_PROMPT_BYTES);
    assert!(request.valid());
    let Request::Generate { prompt, .. } = &mut request;
    prompt.push('x');
    assert!(!request.valid());
    let mut gate = TurnGate::new(6).unwrap();
    assert!(gate.delta(6, 1, &"x".repeat(64 * 1024)).is_ok());
    assert!(gate.delta(6, 2, &"x".repeat(64 * 1024 + 1)).is_err());
    let mut gate = TurnGate::new(7).unwrap();
    let chunk = "y".repeat(64 * 1024);
    for seq in 1..=(MAX_FRAME / (64 * 1024)) as u64 {
        gate.delta(7, seq, &chunk).unwrap();
    }
    assert!(gate
        .delta(7, (MAX_FRAME / (64 * 1024) + 1) as u64, &chunk)
        .is_err());
    let mut oversized = Vec::new();
    let big = Event::Terminal {
        id: 1,
        through: 1,
        error: Some("e".repeat(MAX_FRAME)),
    };
    assert!(send(&mut oversized, &big).is_err());
    let mut zero_len = 0u32.to_le_bytes().to_vec();
    assert!(receive::<Event>(&mut zero_len.as_slice()).is_err());
    let mut huge = (MAX_FRAME as u32 + 1).to_le_bytes().to_vec();
    huge.extend(std::iter::repeat_n(0u8, 16));
    assert!(receive::<Event>(&mut huge.as_slice()).is_err());
    zero_len.clear();
    assert!(receive::<Event>(&mut zero_len.as_slice())
        .unwrap()
        .is_none());
}

#[test]
fn full_turn_stream_round_trip_matches_gate_watermark() {
    let request = generate(11, ResponseMode::Fast);
    assert!(request.valid());
    let mut bytes = Vec::new();
    send(&mut bytes, &request).unwrap();
    let parts = ["<think>ok</think> ", "final", " answer"];
    for (i, part) in parts.iter().enumerate() {
        send(
            &mut bytes,
            &Event::Delta {
                id: 11,
                seq: i as u64 + 1,
                text: part.to_string(),
            },
        )
        .unwrap();
        send(
            &mut bytes,
            &Event::Metrics {
                id: 11,
                report: format!("stage=decoding\ngenerated_tokens={}", i + 1),
            },
        )
        .unwrap();
    }
    send(
        &mut bytes,
        &Event::Terminal {
            id: 11,
            through: parts.len() as u64,
            error: None,
        },
    )
    .unwrap();
    let mut reader = bytes.as_slice();
    assert_eq!(receive::<Request>(&mut reader).unwrap(), Some(request));
    let mut gate = TurnGate::new(11).unwrap();
    let mut text = String::new();
    loop {
        match receive::<Event>(&mut reader).unwrap() {
            Some(Event::Delta {
                id,
                seq,
                text: part,
            }) => {
                gate.delta(id, seq, &part).unwrap();
                text.push_str(&part);
            }
            Some(Event::Metrics { .. }) => {}
            Some(Event::Terminal { id, through, error }) => {
                gate.terminal(id, through).unwrap();
                assert_eq!(error, None);
                break;
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
    assert_eq!(text, "<think>ok</think> final answer");
    assert_eq!(assistant_context(&text), Some("final answer"));
}

#[test]
fn thinking_budget_contract_reserves_half_the_output_for_the_answer() {
    assert_eq!(THINKING_BUDGET_DIVISOR, 2);
    assert_eq!(thinking_budget(0), 0);
    assert_eq!(thinking_budget(1), 0);
    assert_eq!(thinking_budget(512), 256);
    assert_eq!(thinking_budget(u32::MAX), u32::MAX / 2);
    for n in [2u32, 3, 255, 256, 511, 512, 1024, 4096] {
        let budget = thinking_budget(n);
        assert!(budget <= n);
        assert_eq!(budget, n / 2);
        assert!(thinking_budget(n + 1) >= budget);
    }
    // The wire itself carries no budget knob: enforcement stays native-side.
    let with_knob = r#"{"type":"generate","id":2,"prompt":"hi","history":[],"response_mode":"fast","thinking_budget":256}"#;
    assert!(serde_json::from_str::<Request>(with_knob).is_err());
}

#[test]
fn answer_recovery_handles_force_closed_and_leading_close_tag() {
    // Native half-budget recovery force-closes reasoning; the final answer
    // after the injected closing tag is recovered into continuation history.
    let recovered = format!(
        "{}long reasoning\n{}\n\nrecovered answer",
        "<think>", "</think>"
    );
    assert_eq!(assistant_context(&recovered), Some("recovered answer"));
    // The model closed an empty reasoning block without an opening tag.
    assert_eq!(
        assistant_context(&format!("{}final answer", "</think>")),
        Some("final answer")
    );
    assert_eq!(assistant_context(&format!("{}  \n", "</think>")), None);
    // Never fabricated: unclosed reasoning at the output limit has no answer.
    assert_eq!(
        assistant_context(&format!("{}unclosed reasoning", "<think>")),
        None
    );
    assert_eq!(
        assistant_context(&format!("{}reasoning{}", "<think>", "</think>")),
        None
    );
}

#[test]
fn reasoning_only_token_limit_turn_preserves_raw_bytes_and_skips_history() {
    let raw = format!("{}{}", "<think>", "reasoning ".repeat(512));
    assert_eq!(assistant_context(&raw), None);
    let mut bytes = Vec::new();
    send(&mut bytes, &generate(31, ResponseMode::ModelDefault)).unwrap();
    let mut seq = 0u64;
    for chunk in raw.as_bytes().chunks(4096) {
        seq += 1;
        send(
            &mut bytes,
            &Event::Delta {
                id: 31,
                seq,
                text: String::from_utf8(chunk.to_vec()).unwrap(),
            },
        )
        .unwrap();
    }
    send(
        &mut bytes,
        &Event::Terminal {
            id: 31,
            through: seq,
            error: None,
        },
    )
    .unwrap();
    let mut reader = bytes.as_slice();
    assert!(receive::<Request>(&mut reader).unwrap().is_some());
    let mut gate = TurnGate::new(31).unwrap();
    let mut replayed = String::new();
    loop {
        match receive::<Event>(&mut reader).unwrap() {
            Some(Event::Delta { id, seq, text }) => {
                gate.delta(id, seq, &text).unwrap();
                replayed.push_str(&text);
            }
            Some(Event::Terminal { id, through, error }) => {
                gate.terminal(id, through).unwrap();
                assert_eq!(error, None);
                break;
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
    assert_eq!(replayed, raw);
    assert_eq!(assistant_context(&replayed), None);
    let mut request = generate(32, ResponseMode::Fast);
    let Request::Generate { history, .. } = &mut request;
    history.push(Turn {
        user: "q".into(),
        assistant: String::new(),
    });
    assert!(!request.valid());
}
