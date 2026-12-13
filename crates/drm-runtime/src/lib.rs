//! Minimal, synchronous bootstrap candidate for CORE-01.
//! No external engine, model, UI, network, storage or background worker.
//! Public types here are internal runtime types, not the shared IPC contract.

#![forbid(unsafe_code)]

use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeState {
    Created,
    Ready,
    Stopped,
}

impl RuntimeState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Ready => "ready",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeStatus {
    pub state: RuntimeState,
    pub model_required: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    InvalidTransition {
        from: RuntimeState,
        operation: &'static str,
    },
}

impl RuntimeError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidTransition { .. } => "runtime.invalid_transition",
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidTransition { from, operation } => {
                write!(
                    f,
                    "{}: cannot {} from {}",
                    self.code(),
                    operation,
                    from.as_str()
                )
            }
        }
    }
}

impl std::error::Error for RuntimeError {}

/// Single owner of the synchronous bootstrap lifecycle.
/// No process-wide global state and no implicit activation.
#[derive(Debug)]
pub struct Runtime {
    state: RuntimeState,
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            state: RuntimeState::Created,
        }
    }

    pub const fn status(&self) -> RuntimeStatus {
        RuntimeStatus {
            state: self.state,
            model_required: false,
        }
    }

    /// Start exactly once. A stopped runtime is not silently restarted.
    pub fn start(&mut self) -> Result<(), RuntimeError> {
        match self.state {
            RuntimeState::Created => {
                self.state = RuntimeState::Ready;
                Ok(())
            }
            from => Err(RuntimeError::InvalidTransition {
                from,
                operation: "start",
            }),
        }
    }

    /// Stop the bootstrap; repeating shutdown is harmless.
    /// No worker cleanup is claimed: this slice starts no workers.
    pub fn shutdown(&mut self) -> Result<(), RuntimeError> {
        match self.state {
            RuntimeState::Ready => {
                self.state = RuntimeState::Stopped;
                Ok(())
            }
            RuntimeState::Stopped => Ok(()),
            from => Err(RuntimeError::InvalidTransition {
                from,
                operation: "shutdown",
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_inactive_and_does_not_require_model() {
        let runtime = Runtime::new();
        assert_eq!(runtime.status().state, RuntimeState::Created);
        assert!(!runtime.status().model_required);
    }

    #[test]
    fn explicit_start_and_shutdown() {
        let mut runtime = Runtime::new();
        runtime.start().unwrap();
        assert_eq!(runtime.status().state, RuntimeState::Ready);
        runtime.shutdown().unwrap();
        assert_eq!(runtime.status().state, RuntimeState::Stopped);
    }

    #[test]
    fn duplicate_start_does_not_change_state() {
        let mut runtime = Runtime::new();
        runtime.start().unwrap();
        assert_eq!(
            runtime.start(),
            Err(RuntimeError::InvalidTransition {
                from: RuntimeState::Ready,
                operation: "start",
            })
        );
        assert_eq!(runtime.status().state, RuntimeState::Ready);
    }

    #[test]
    fn shutdown_before_start_is_rejected() {
        let mut runtime = Runtime::new();
        assert!(runtime.shutdown().is_err());
        assert_eq!(runtime.status().state, RuntimeState::Created);
    }

    #[test]
    fn repeated_shutdown_is_idempotent() {
        let mut runtime = Runtime::new();
        runtime.start().unwrap();
        runtime.shutdown().unwrap();
        runtime.shutdown().unwrap();
        assert_eq!(runtime.status().state, RuntimeState::Stopped);
    }

    #[test]
    fn stopped_runtime_cannot_restart() {
        let mut runtime = Runtime::new();
        runtime.start().unwrap();
        runtime.shutdown().unwrap();
        assert!(runtime.start().is_err());
        assert_eq!(runtime.status().state, RuntimeState::Stopped);
    }

    #[test]
    fn independent_instances_do_not_share_state() {
        let mut first = Runtime::new();
        let second = Runtime::new();
        first.start().unwrap();
        assert_eq!(second.status().state, RuntimeState::Created);
    }

    #[test]
    fn runtime_error_code_is_stable() {
        let mut runtime = Runtime::new();
        let error = runtime.shutdown().unwrap_err();
        assert_eq!(error.code(), "runtime.invalid_transition");
        assert_eq!(
            error.to_string(),
            "runtime.invalid_transition: cannot shutdown from created"
        );
    }
}

/// Owned process lifecycle candidate; does not launch or prove isolation.
pub mod worker;

/// Bounded worker pipe framing.
pub mod transport;
