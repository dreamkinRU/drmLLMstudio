//! Native-only dispatch admission. The trusted launcher must validate the
//! worker binary and containment independently of this state machine.
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionError {
    Invalid,
    Cancelled,
    AlreadyDispatched,
}

/// The immutable request belongs to one generation, not to an arbitrary prompt.
pub struct NativeAdmission {
    generation_id: u64,
    dispatched: AtomicBool,
    cancelled: AtomicBool,
}

impl NativeAdmission {
    // The pinned reference fixture needs the same one-shot admission gate.
    // Never expose arbitrary admission construction in a production build.
    #[cfg(any(test, feature = "reference-fixture"))]
    pub fn new(generation_id: u64) -> Result<Self, AdmissionError> {
        if generation_id == 0 { return Err(AdmissionError::Invalid); }
        Ok(Self {
            generation_id,
            dispatched: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        })
    }

    #[cfg(any(test, feature = "reference-fixture"))]
    pub fn cancel(&self, generation_id: u64) -> Result<(), AdmissionError> {
        if generation_id != self.generation_id { return Err(AdmissionError::Invalid); }
        self.cancelled.store(true, Ordering::Release);
        Ok(())
    }

    /// Read the cancellation state only in the pinned reference fixture.
    /// A production worker must obtain it from the one-shot admit() result.
    #[cfg(feature = "reference-fixture")]
    pub fn cancellation_flag(&self) -> &AtomicBool {
        &self.cancelled
    }

    /// Consume the one-shot permit before handing execution to llama.cpp.
    /// Callers must inspect the cancellation flag again before native decode.
    pub fn admit(&self, generation_id: u64) -> Result<&AtomicBool, AdmissionError> {
        if generation_id != self.generation_id { return Err(AdmissionError::Invalid); }
        if self.cancelled.load(Ordering::Acquire) { return Err(AdmissionError::Cancelled); }
        if self.dispatched.swap(true, Ordering::AcqRel) {
            return Err(AdmissionError::AlreadyDispatched);
        }
        if self.cancelled.load(Ordering::Acquire) { return Err(AdmissionError::Cancelled); }
        Ok(&self.cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_before_generate_revokes_native_permit() {
        let gate = NativeAdmission::new(7).unwrap();
        gate.cancel(7).unwrap();
        assert_eq!(gate.admit(7).err(), Some(AdmissionError::Cancelled));
    }

    #[test]
    fn cancel_during_decode_is_visible_to_decoder() {
        let gate = NativeAdmission::new(7).unwrap();
        let flag = gate.admit(7).unwrap();
        assert!(!flag.load(Ordering::Acquire));
        gate.cancel(7).unwrap();
        assert!(flag.load(Ordering::Acquire));
    }

    #[test]
    fn cancellation_cannot_be_reversed_by_later_admission() {
        let gate = NativeAdmission::new(9).unwrap();
        gate.cancel(9).unwrap();
        assert_eq!(gate.admit(9).err(), Some(AdmissionError::Cancelled));
        gate.cancel(9).unwrap();
        assert_eq!(gate.admit(9).err(), Some(AdmissionError::Cancelled));
    }

    #[test]
    fn cancellation_rejects_reuse_after_successful_admission() {
        let gate = NativeAdmission::new(9).unwrap();
        let flag = gate.admit(9).unwrap();
        gate.cancel(9).unwrap();
        assert!(flag.load(Ordering::Acquire));
        assert_eq!(gate.admit(9).err(), Some(AdmissionError::Cancelled));
    }

    #[test]
    fn one_shot_and_identity_enforced() {
        assert!(NativeAdmission::new(0).is_err());
        let gate = NativeAdmission::new(7).unwrap();
        assert_eq!(gate.admit(8).err(), Some(AdmissionError::Invalid));
        assert!(gate.admit(7).is_ok());
        assert_eq!(gate.admit(7).err(), Some(AdmissionError::AlreadyDispatched));
        assert_eq!(gate.cancel(8), Err(AdmissionError::Invalid));
    }
}
