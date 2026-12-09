//! Compile-only API compatibility probe. Deliberately no launch or executable.
#![forbid(unsafe_code)]

#[cfg(windows)]
pub mod signatures {
    use sandboxrs_windows::{
        BackendKind, BackendPreference, Sandbox, SandboxBuilder, SandboxChild, SandboxCommand,
        SandboxError, Stdio,
    };
    use std::{path::Path, process::ExitStatus, time::Duration};

    // These functions are type-checked, not invoked by CI. Do not call them
    // until the reviewed isolation profile and launch trust boundary exist.
    pub fn configuration(workspace: &Path) -> SandboxBuilder {
        Sandbox::builder(workspace)
            .preferred_backend(BackendPreference::AppContainer)
            .max_processes(1)
            .max_memory(256 * 1024 * 1024)
            .timeout(Duration::from_secs(10))
    }

    pub fn configure_command<'a>(
        sandbox: &'a Sandbox,
        executable: &Path,
        workspace: &Path,
    ) -> SandboxCommand<'a> {
        let mut command = sandbox.command(executable);
        command
            .current_dir(workspace)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        command
    }

    pub fn backend(child: &SandboxChild) -> BackendKind {
        child.backend()
    }

    // Root exit is NOT sufficient proof of Job/tree exit.
    pub fn poll_root(child: &mut SandboxChild) -> Result<Option<ExitStatus>, SandboxError> {
        child.try_wait()
    }

    /// Candidate Job-wide completion API; no root-exit substitution.
    pub fn poll_scope(child: &mut SandboxChild) -> Result<Option<ExitStatus>, SandboxError> {
        child.try_wait_scope()
    }

    pub fn terminate(child: &mut SandboxChild) -> Result<(), SandboxError> {
        child.kill()
    }
}
