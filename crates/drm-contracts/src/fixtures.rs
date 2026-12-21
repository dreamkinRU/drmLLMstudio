//! Executable golden fixtures for docs/contracts/FIXTURE_PLAN.md.
//! Only cases whose semantics exist in the current pure contract logic are
//! implemented here. Native/Windows/storage/CHAT-01 cases remain NOT RUN and
//! are tracked in the plan's execution-evidence appendix. Test names carry
//! the plan's case IDs so evidence can be traced back to the registry.
use crate::stream::StreamTracker;
use crate::{
    classify_delta, validate_version, ContractError, DeltaDisposition, GenerationState,
    OperationState, Sequence, Watermarks,
};
use std::str::FromStr;

fn seq(value: u64) -> Sequence {
    Sequence::from(value)
}

#[test]
fn fx_st_01_duplicate_delta_classified_not_appended() {
    // FX-ST-01: deltas 1,2,2,3; duplicate 2 -> text 1+2+3 exactly once.
    let mut tracker = StreamTracker::new("e1");
    assert_eq!(
        tracker.observe("e1", seq(1)).unwrap(),
        DeltaDisposition::Append
    );
    assert_eq!(
        tracker.observe("e1", seq(2)).unwrap(),
        DeltaDisposition::Append
    );
    assert_eq!(
        tracker.observe("e1", seq(2)).unwrap(),
        DeltaDisposition::Duplicate
    );
    assert_eq!(
        tracker.observe("e1", seq(3)).unwrap(),
        DeltaDisposition::Append
    );
    assert_eq!(tracker.seen(), seq(3));
}

#[test]
fn fx_st_02_gap_requires_resync_not_blind_append() {
    // FX-ST-02: delta 3 with 2 absent -> no blind append; replay/snapshot required.
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(1)).unwrap();
    assert_eq!(
        tracker.observe("e1", seq(3)).unwrap(),
        DeltaDisposition::ResyncRequired
    );
    assert_eq!(tracker.seen(), seq(1));
}

#[test]
fn fx_st_04_epoch_change_forces_resync_reset() {
    // FX-ST-04 (tracker half): a new epoch resets the watermark and becomes current.
    // Ignoring a stale epoch after an authoritative snapshot belongs to CHAT-01
    // replay authorization: NOT RUN at this layer.
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(5)).unwrap();
    assert_eq!(
        tracker.observe("e2", seq(1)).unwrap(),
        DeltaDisposition::Append
    );
    assert_eq!(tracker.epoch(), "e2");
    assert_eq!(tracker.seen(), seq(1));
}

#[test]
fn fx_st_05_uint64_boundaries_exact_beyond_js_number() {
    // FX-ST-05: 9007199254740992 then 9007199254740993 (2^53, 2^53+1) — exact
    // uint64 ordering as canonical decimal strings, no JS Number precision loss.
    let a = Sequence::from_str("9007199254740992").unwrap();
    let b = Sequence::from_str("9007199254740993").unwrap();
    assert_eq!(a.get(), 9_007_199_254_740_992);
    assert_eq!(b.get(), 9_007_199_254_740_993);
    assert!(a < b);
    assert_eq!(a.checked_next(), Some(b));
    assert_eq!(classify_delta(a, b).unwrap(), DeltaDisposition::Append);
    // Canonical form: leading zeros and overflow are rejected.
    assert!(Sequence::from_str("09007199254740993").is_err());
    assert!(Sequence::from_str("18446744073709551616").is_err());
    assert_eq!(
        Sequence::from_str("18446744073709551615").unwrap().get(),
        u64::MAX
    );
    assert_eq!(Sequence::from(u64::MAX).checked_next(), None);
}

#[test]
fn fx_st_06_terminal_state_locks_stream() {
    // FX-ST-06 (classification half): a terminal outcome is authoritative and locks
    // the stream; later deltas are rejected, never silently appended. Snapshot/status
    // query after a lost terminal notification is storage-side: NOT RUN here.
    let mut tracker = StreamTracker::new("e1");
    tracker.observe("e1", seq(1)).unwrap();
    tracker.finish(GenerationState::Completed).unwrap();
    assert!(tracker.is_terminal());
    assert_eq!(
        tracker.observe("e1", seq(2)),
        Err(ContractError::InvalidTransition)
    );
    let mut other = StreamTracker::new("e1");
    assert_eq!(
        other.finish(GenerationState::Streaming),
        Err(ContractError::InvalidTransition)
    );
}

#[test]
fn fx_op_07_unknown_contract_version_rejected() {
    // FX-OP-07 (version half): unknown version -> typed reject, no effect.
    // The unknown command discriminant is covered by the TS compatibility fixture
    // (@ts-expect-error on system.exec).
    assert!(validate_version("0.2").is_ok());
    assert_eq!(
        validate_version("9.9"),
        Err(ContractError::UnsupportedVersion)
    );
    assert_eq!(validate_version(""), Err(ContractError::UnsupportedVersion));
}

#[test]
fn fx_snapshot_watermarks_persisted_never_exceeds_through() {
    // Snapshot invariant: persistedThroughSeq <= throughSeq (CHAT-05 durability).
    assert!(Watermarks::new(seq(2), seq(1)).is_ok());
    assert!(Watermarks::new(seq(2), seq(2)).is_ok());
    assert_eq!(
        Watermarks::new(seq(1), seq(2)),
        Err(ContractError::InvalidWatermark)
    );
}

#[test]
fn fx_op_state_machine_rejects_invalid_transitions() {
    // OperationStatus state machine: terminal outcomes immutable, no backward edges.
    use OperationState::*;
    assert_eq!(AwaitingConfirmation.transition(Accepted), Ok(Accepted));
    assert_eq!(Accepted.transition(Queued), Ok(Queued));
    assert_eq!(Queued.transition(Running), Ok(Running));
    assert_eq!(Running.transition(Succeeded), Ok(Succeeded));
    assert_eq!(
        Running.transition(Queued),
        Err(ContractError::InvalidTransition)
    );
    assert_eq!(
        Succeeded.transition(Running),
        Err(ContractError::InvalidTransition)
    );
    assert_eq!(
        Cancelled.transition(Accepted),
        Err(ContractError::InvalidTransition)
    );
}

#[test]
fn fx_sequence_zero_is_watermark_not_delta() {
    // Sequence domain: zero is a valid watermark, never a delta sequence.
    assert_eq!(Sequence::ZERO.get(), 0);
    assert_eq!(
        classify_delta(Sequence::ZERO, Sequence::ZERO),
        Err(ContractError::InvalidSequence)
    );
    assert_eq!(
        classify_delta(seq(1), Sequence::ZERO),
        Err(ContractError::InvalidSequence)
    );
}
