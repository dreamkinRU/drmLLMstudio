use drm_contracts::stream::StreamTracker;
use drm_contracts::{ContractError, DeltaDisposition, GenerationState, Sequence};

fn seq(n: u64) -> Sequence {
    n.to_string().parse().unwrap()
}

#[test]
fn append_duplicate_and_gap_classification() {
    let mut tracker = StreamTracker::new("e1");
    assert_eq!(tracker.observe("e1", seq(1)), Ok(DeltaDisposition::Append));
    assert_eq!(tracker.seen(), seq(1));
    assert_eq!(
        tracker.observe("e1", seq(1)),
        Ok(DeltaDisposition::Duplicate)
    );
    assert_eq!(tracker.seen(), seq(1));
    assert_eq!(
        tracker.observe("e1", seq(3)),
        Ok(DeltaDisposition::ResyncRequired)
    );
    assert_eq!(tracker.seen(), seq(1));
    assert_eq!(
        tracker.observe("e1", Sequence::ZERO),
        Err(ContractError::InvalidSequence)
    );
    assert_eq!(tracker.observe("e1", seq(2)), Ok(DeltaDisposition::Append));
    assert_eq!(tracker.seen(), seq(2));
}

#[test]
fn epoch_change_forces_resync_and_resets_watermark() {
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(5)).unwrap();
    assert_eq!(tracker.observe("e2", seq(1)), Ok(DeltaDisposition::Append));
    assert_eq!(tracker.epoch(), "e2");
    assert_eq!(tracker.seen(), seq(1));
    assert_eq!(
        tracker.observe("", seq(2)),
        Err(ContractError::InvalidSequence)
    );
    assert_eq!(tracker.epoch(), "e2");
}

#[test]
fn terminal_locks_the_stream() {
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(1)).unwrap();
    assert_eq!(
        tracker.finish(GenerationState::Streaming),
        Err(ContractError::InvalidTransition)
    );
    tracker.finish(GenerationState::Completed).unwrap();
    assert!(tracker.is_terminal());
    assert_eq!(
        tracker.observe("e1", seq(2)),
        Err(ContractError::InvalidTransition)
    );
    assert_eq!(
        tracker.observe("e2", seq(1)),
        Err(ContractError::InvalidTransition)
    );
    assert_eq!(tracker.seen(), seq(1));
}

#[test]
fn rejected_delta_in_new_epoch_preserves_accepted_stream() {
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(1)).unwrap();
    assert_eq!(
        tracker.observe("e2", Sequence::ZERO),
        Err(ContractError::InvalidSequence)
    );
    assert_eq!(tracker.epoch(), "e1");
    assert_eq!(tracker.seen(), seq(1));
    assert_eq!(tracker.observe("e1", seq(2)), Ok(DeltaDisposition::Append));
}
