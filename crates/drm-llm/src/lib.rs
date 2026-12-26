//! G2 engine-boundary candidate. No engine execution or user generation.
#![forbid(unsafe_code)]

pub mod catalog;
pub mod download;
pub mod gguf;
pub mod protocol;

pub mod registry;
pub mod session;
pub mod transcript;

pub mod launcher_exchange;

pub mod pipe_transport;

pub mod local_wire;
