use drm_contracts::*;

fn seq(value: &str) -> Sequence {
    value.parse().unwrap()
}

#[test]
fn version_is_exact() {
    assert_eq!(validate_version("0.2"), Ok(()));
    assert_eq!(
        validate_version("0.3"),
        Err(ContractError::UnsupportedVersion)
    );
}

#[test]
fn operation_wire_roundtrip() {
    for value in OperationState::WIRE_VALUES {
        assert_eq!(value.parse::<OperationState>().unwrap().as_str(), *value);
    }
    assert_eq!(
        "unknown".parse::<OperationState>(),
        Err(ContractError::UnknownEnumValue)
    );
}

#[test]
fn confirmation_can_accept_or_reject_but_not_execute() {
    use OperationState::*;
    assert_eq!(AwaitingConfirmation.transition(Accepted), Ok(Accepted));
    assert_eq!(AwaitingConfirmation.transition(Rejected), Ok(Rejected));
    assert_eq!(
        AwaitingConfirmation.transition(Running),
        Err(ContractError::InvalidTransition)
    );
}

#[test]
fn cancel_race_allows_actual_completion() {
    use OperationState::*;
    assert_eq!(Running.transition(Cancelling), Ok(Cancelling));
    assert_eq!(Cancelling.transition(Succeeded), Ok(Succeeded));
    assert_eq!(Cancelling.transition(Cancelled), Ok(Cancelled));
}

#[test]
fn terminal_states_cannot_be_reopened() {
    for value in OperationState::WIRE_VALUES {
        let state: OperationState = value.parse().unwrap();
        if state.is_terminal() {
            for next in OperationState::WIRE_VALUES {
                assert_eq!(
                    state.transition(next.parse().unwrap()),
                    Err(ContractError::InvalidTransition)
                );
            }
        }
    }
}

#[test]
fn unknown_external_outcome_is_terminal() {
    assert!(OperationState::OutcomeUnknown.is_terminal());
    assert_eq!(
        OperationState::Running.transition(OperationState::OutcomeUnknown),
        Ok(OperationState::OutcomeUnknown)
    );
}

#[test]
fn sequences_are_exact_above_js_safe_integer() {
    let a = seq("9007199254740992");
    let b = seq("9007199254740993");
    assert!(a < b);
    assert_eq!(a.checked_next(), Some(b));
    assert_eq!(b.to_string(), "9007199254740993");
}

#[test]
fn invalid_sequences_are_rejected() {
    for value in [
        "",
        "00",
        "01",
        "-1",
        "+1",
        " 1",
        "1.0",
        "1e2",
        "18446744073709551616",
        "١",
    ] {
        assert_eq!(
            value.parse::<Sequence>(),
            Err(ContractError::InvalidSequence)
        );
    }
}

#[test]
fn max_sequence_does_not_wrap() {
    let max = seq("18446744073709551615");
    assert_eq!(max.get(), u64::MAX);
    assert_eq!(max.checked_next(), None);
}

#[test]
fn persisted_watermark_cannot_exceed_text() {
    assert_eq!(
        Watermarks::new(seq("2"), seq("3")),
        Err(ContractError::InvalidWatermark)
    );
    let valid = Watermarks::new(seq("3"), seq("2")).unwrap();
    assert_eq!(valid.through(), seq("3"));
    assert_eq!(valid.persisted(), seq("2"));
}

#[test]
fn duplicate_gap_and_next_are_distinct() {
    assert_eq!(
        classify_delta(seq("2"), seq("2")),
        Ok(DeltaDisposition::Duplicate)
    );
    assert_eq!(
        classify_delta(seq("2"), seq("3")),
        Ok(DeltaDisposition::Append)
    );
    assert_eq!(
        classify_delta(seq("2"), seq("4")),
        Ok(DeltaDisposition::ResyncRequired)
    );
    assert_eq!(
        classify_delta(Sequence::ZERO, Sequence::ZERO),
        Err(ContractError::InvalidSequence)
    );
}

#[test]
fn enum_projection_has_stable_wire_names() {
    let output = typescript_enums();
    assert!(output.contains("export const CONTRACT_VERSION = \"0.2\" as const;"));
    assert!(output.contains("\"outcome_unknown\""));
    assert!(output.contains(
        "export type EvidenceStatus = \"measured\" | \"estimated\" | \"unknown\" | \"stale\";"
    ));
    assert_eq!(output.matches("export type ").count(), 5);
}
