//! Candidate native ownership boundary. No public constructor or execution API.
//! Must be integrated with a trusted policy loader and Windows staging before use.
//! This module deliberately cannot mint a permit from caller-supplied digests.
use std::fs::File;

pub(crate) struct VerifiedRelease {
    build: String,
    worker: [u8; 32],
    model: [u8; 32],
}

pub(crate) struct VerifiedStaging {
    release: VerifiedRelease,
    // Ownership is retained until the consuming session is dropped.
    _files: Vec<File>,
}

pub(crate) struct LaunchPermit(VerifiedStaging);

impl LaunchPermit {
    pub(crate) fn consume(self) -> ProtectedSession {
        ProtectedSession(self.0)
    }
}

pub(crate) struct ProtectedSession(VerifiedStaging);

impl ProtectedSession {
    pub(crate) fn expectations(&self) -> (&str, &[u8; 32], &[u8; 32]) {
        let release = &self.0.release;
        (&release.build, &release.worker, &release.model)
    }
}

// No constructors yet: until the authenticated policy and native pinning
// implementation exist, this boundary is intentionally uninhabited externally.
// Do not wire it to launch_verified or advertise it as a working permit.
