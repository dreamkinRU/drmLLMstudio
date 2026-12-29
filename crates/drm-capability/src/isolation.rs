use crate::error::CapabilityError;
use serde::{Deserialize, Serialize};

/// Windows isolation as a *contract*: this crate defines the request and the
/// pre-resume proof checklist and verifies that a host-reported proof is
/// complete and consistent. It performs no OS calls and contains no unsafe;
/// enforcement belongs to the host (AppContainer token, owned Job object).

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkPolicy {
    Deny,
    LoopbackOnly,
    AllowList(Vec<String>),
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        Self::Deny
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuPolicy {
    Deny,
    Allow,
}

impl Default for GpuPolicy {
    fn default() -> Self {
        Self::Deny
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct JobLimits {
    pub memory_mb: u64,
    pub max_processes: u32,
    pub wall_time_sec: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct IsolationRequest {
    pub app_container: bool,
    pub job_limits: JobLimits,
    pub env_clear: bool,
    #[serde(default)]
    pub network: NetworkPolicy,
    #[serde(default)]
    pub gpu: GpuPolicy,
    pub working_directory: String,
}

impl Default for IsolationRequest {
    fn default() -> Self {
        Self {
            app_container: true,
            job_limits: JobLimits {
                memory_mb: 512,
                max_processes: 4,
                wall_time_sec: 300,
            },
            env_clear: true,
            network: NetworkPolicy::Deny,
            gpu: GpuPolicy::Deny,
            working_directory: String::new(),
        }
    }
}

/// Host-reported proof about a suspended process, checked before resume.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct PreResumeProof {
    pub token_is_app_container: bool,
    pub expected_sid: String,
    pub actual_sid: String,
    pub zero_capabilities: bool,
    pub job_membership: bool,
    pub handle_allowlist_ok: bool,
    pub env_allowlist_ok: bool,
    pub dll_inventory_complete: bool,
}

/// The verified contract handed back to the host for enforcement.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolationContract {
    pub app_container: bool,
    pub job_limits: JobLimits,
    pub env_clear: bool,
    pub network: NetworkPolicy,
    pub gpu: GpuPolicy,
    pub verified_sid: String,
}

/// Pure verification of the pre-resume proof. Every check must pass; the
/// process must not be resumed otherwise (host responsibility).
pub fn verify_pre_resume(
    request: &IsolationRequest,
    proof: &PreResumeProof,
) -> Result<IsolationContract, CapabilityError> {
    let mut missing = Vec::new();
    if request.app_container && !proof.token_is_app_container {
        missing.push("token_is_app_container");
    }
    if proof.expected_sid != proof.actual_sid || proof.expected_sid.is_empty() {
        missing.push("sid_mismatch");
    }
    if !proof.zero_capabilities {
        missing.push("zero_capabilities");
    }
    if !proof.job_membership {
        missing.push("job_membership");
    }
    if !proof.handle_allowlist_ok {
        missing.push("handle_allowlist");
    }
    if request.env_clear && !proof.env_allowlist_ok {
        missing.push("env_allowlist");
    }
    if !proof.dll_inventory_complete {
        missing.push("dll_inventory");
    }
    if !missing.is_empty() {
        return Err(CapabilityError::IsolationProofIncomplete(missing.join(",")));
    }
    Ok(IsolationContract {
        app_container: request.app_container,
        job_limits: request.job_limits.clone(),
        env_clear: request.env_clear,
        network: request.network.clone(),
        gpu: request.gpu.clone(),
        verified_sid: proof.actual_sid.clone(),
    })
}
