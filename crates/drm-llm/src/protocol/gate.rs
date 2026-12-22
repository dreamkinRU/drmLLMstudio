use super::types::{id, valid_control, Capability, Control, ProtocolError};
use super::VERSION;

/// Check declared build/version against trusted launch expectations. This is
/// protocol compatibility only; a worker's self-report is not binary trust.
pub fn negotiate(
    hello: &Control,
    ack: &Control,
    expected_build: &str,
) -> Result<Vec<Capability>, ProtocolError> {
    match (hello, ack) {
        (
            Control::Hello {
                min_version,
                max_version,
            },
            Control::HelloAck {
                version,
                build_id,
                capabilities,
            },
        ) if valid_control(hello)
            && valid_control(ack)
            && id(expected_build)
            && *version == VERSION
            && min_version <= version
            && version <= max_version
            && build_id == expected_build =>
        {
            Ok(capabilities.clone())
        }
        _ => Err(ProtocolError::Negotiation),
    }
}

/// One admitted generation, with a single successful negotiation and dispatch.
pub struct GenerationGate {
    expected_build: String,
    prompt: String,
    generation_id: u64,
    negotiated: bool,
    dispatched: bool,
    cancelled: bool,
}

impl GenerationGate {
    pub fn new(
        expected_build: String,
        prompt: String,
        generation_id: u64,
    ) -> Result<Self, ProtocolError> {
        if !id(&expected_build)
            || generation_id == 0
            || prompt.is_empty()
            || prompt.len() > 128 * 1024
        {
            return Err(ProtocolError::InvalidControl);
        }
        Ok(Self {
            expected_build,
            prompt,
            generation_id,
            negotiated: false,
            dispatched: false,
            cancelled: false,
        })
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    pub fn is_negotiated(&self) -> bool {
        self.negotiated && !self.cancelled
    }

    pub fn is_dispatched(&self) -> bool {
        self.dispatched
    }

    pub fn hello(&self) -> Control {
        Control::Hello {
            min_version: VERSION,
            max_version: VERSION,
        }
    }

    pub fn accept_ack(&mut self, ack: &Control) -> Result<(), ProtocolError> {
        if self.negotiated || self.cancelled {
            return Err(ProtocolError::Negotiation);
        }
        let capabilities = negotiate(&self.hello(), ack, &self.expected_build)?;
        if !capabilities.contains(&Capability::Generate)
            || !capabilities.contains(&Capability::Cancel)
        {
            return Err(ProtocolError::Negotiation);
        }
        self.negotiated = true;
        Ok(())
    }

    /// Consume the dispatch permit before returning the command. A failed
    /// enqueue requires aborting the generation, not replaying it.
    pub fn generate(
        &mut self,
        prompt: &str,
        max_new_tokens: u32,
    ) -> Result<Control, ProtocolError> {
        if !self.negotiated || self.dispatched || self.cancelled {
            return Err(ProtocolError::Negotiation);
        }
        if prompt != self.prompt || !(1..=4096).contains(&max_new_tokens) {
            return Err(ProtocolError::InvalidControl);
        }
        self.dispatched = true;
        Ok(Control::Generate {
            generation_id: self.generation_id,
            prompt: self.prompt.clone(),
            max_new_tokens,
        })
    }
}
