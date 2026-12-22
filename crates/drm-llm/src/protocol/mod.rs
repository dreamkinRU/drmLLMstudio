//! LLM-01: bounded framed codec, independent control/data streams.
//! Invalid frames are fatal to the connection; no scan-for-magic resynchronization.

// v2 makes the final text watermark mandatory on the independent control stream.
pub const VERSION: u16 = 2;
pub const HEADER_BYTES: usize = 28;
pub const MAX_CONTROL_BYTES: usize = 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 64 * 1024;

mod channels;
mod frame;
mod gate;
mod types;

pub use channels::{ClosingControl, IncomingChannels, OutgoingControl};
pub use frame::{decode_packet, read_frame, write_frame};
pub use gate::{negotiate, GenerationGate};
pub use types::{Capability, Channel, Control, Frame, ProtocolError, TerminalState};

#[cfg(test)]
mod tests;
