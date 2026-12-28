//! Initial typed external DTO projection. Validation and authorization are separate.
use crate::{
    CapabilityStatus, EvidenceStatus, GenerationState, OperationState, RetryDisposition, Sequence,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct GenerateParams {
    pub session_id: String,
    pub instance_id: String,
    pub input: String,
    pub expected_revision: String,
    pub profile_id: String,
}

/// Cancellation is scoped to the authenticated session AND generation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct CancelGenerationParams {
    pub session_id: String,
    pub generation_id: String,
    pub stream_epoch: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum CancellationOutcome {
    Requested,
    AlreadyStopping,
    AlreadyCompleted,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct CancelGenerationResult {
    pub generation_id: String,
    pub outcome: CancellationOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LoadParams {
    pub artifact_id: String,
    pub engine_build_id: String,
    pub profile_id: String,
    pub plan_revision: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct RegisterParams {
    pub broker_selection: String,
    pub mode: RegistrationMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum RegistrationMode {
    Reference,
    Import,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct SettingsPatch {
    pub scope: String,
    pub base_revision: String,
    pub max_telemetry_hz: Option<u16>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct CreateSessionParams {
    pub session_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ReadGenerationParams {
    pub generation_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ReadHistoryParams {
    pub session_id: String,
    pub limit: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub generation_id: String,
    pub state: GenerationState,
    #[ts(type = "string")]
    pub persisted_seq: Sequence,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "command", content = "params")]
#[ts(tag = "command", content = "params")]
#[serde(deny_unknown_fields)]
pub enum Command {
    #[serde(rename = "system.get_status")]
    #[ts(rename = "system.get_status")]
    GetStatus,
    #[serde(rename = "hardware.get_snapshot")]
    #[ts(rename = "hardware.get_snapshot")]
    HardwareSnapshot,
    #[serde(rename = "performance.get_snapshot")]
    #[ts(rename = "performance.get_snapshot")]
    PerformanceSnapshot,
    #[serde(rename = "models.register")]
    #[ts(rename = "models.register")]
    RegisterModel(RegisterParams),
    #[serde(rename = "inference.load")]
    #[ts(rename = "inference.load")]
    Load(LoadParams),
    #[serde(rename = "inference.generate")]
    #[ts(rename = "inference.generate")]
    Generate(GenerateParams),
    #[serde(rename = "inference.cancel_generation")]
    #[ts(rename = "inference.cancel_generation")]
    CancelGeneration(CancelGenerationParams),
    #[serde(rename = "sessions.create")]
    #[ts(rename = "sessions.create")]
    CreateSession(CreateSessionParams),
    #[serde(rename = "sessions.get_generation")]
    #[ts(rename = "sessions.get_generation")]
    ReadGeneration(ReadGenerationParams),
    #[serde(rename = "sessions.read_history")]
    #[ts(rename = "sessions.read_history")]
    ReadHistory(ReadHistoryParams),
    #[serde(rename = "settings.patch")]
    #[ts(rename = "settings.patch")]
    PatchSettings(SettingsPatch),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct OperationRequest {
    pub contract_version: String,
    pub operation_id: String,
    pub request: Command,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct StructuredError {
    pub code: String,
    pub category: String,
    pub operation_id: String,
    pub message: String,
    pub retry: RetryDisposition,
    pub state_impact: String,
    pub suggested_action: Option<String>,
    pub diagnostic_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct OperationStatus {
    pub operation_id: String,
    pub state: OperationState,
    pub revision: String,
    pub error: Option<StructuredError>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Delta {
    pub generation_id: String,
    pub stream_epoch: String,
    #[ts(type = "string")]
    pub seq: Sequence,
    pub append_utf8: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub generation_id: String,
    pub stream_epoch: String,
    #[ts(type = "string")]
    pub through_seq: Sequence,
    #[ts(type = "string")]
    pub persisted_through_seq: Sequence,
    pub text: String,
    pub status: GenerationState,
    pub revision: String,
}

impl Snapshot {
    pub fn validate(&self) -> Result<(), crate::ContractError> {
        crate::Watermarks::new(self.through_seq, self.persisted_through_seq).map(|_| ())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct MetricSample {
    pub metric_id: String,
    pub value: Option<f64>,
    pub status: EvidenceStatus,
    pub sampled_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub name: String,
    pub status: CapabilityStatus,
    pub reason: Option<String>,
}

/// Adapter contract v0.1: read-only status projection for Visual.
/// Host-enriched fields (app version, release tag, update result) are filled
/// by the trusted host after Core returns the runtime status.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct StatusResult {
    pub state: String,
    pub model_required: bool,
    pub inference_available: bool,
    pub app_version: Option<String>,
    pub release_tag: Option<String>,
    pub update_result: Option<String>,
}

/// Adapter contract v0.1: single GPU adapter projection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct GpuInfo {
    pub name: String,
    pub dedicated_bytes: Option<String>,
    pub software: bool,
}

/// Adapter contract v0.1: read-only hardware passport for Visual.
/// Byte counts are canonical decimal strings; null means unknown, not zero.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HardwarePassport {
    pub cpu: Option<String>,
    pub logical_cpus: Option<u32>,
    pub ram_total_bytes: Option<String>,
    pub ram_available_bytes: Option<String>,
    pub gpus: Option<Vec<GpuInfo>>,
    pub os: Option<String>,
    pub architecture: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct PerformanceSnapshot {
    pub generation_id: Option<String>,
    pub session_id: Option<String>,
    pub stage: Option<String>,
    pub backend: Option<String>,
    pub device: Option<String>,
    pub model_load_ms: Option<u32>,
    pub first_token_ms: Option<u32>,
    pub prefill_ms: Option<u32>,
    pub decode_ms: Option<u32>,
    pub elapsed_ms: Option<u32>,
    pub generated_tokens: Option<u32>,
    pub decode_tokens_per_second: Option<f64>,
    pub gpu_total_bytes: Option<String>,
    pub gpu_free_bytes: Option<String>,
    pub ram_total_bytes: Option<String>,
    pub ram_available_bytes: Option<String>,
    pub model_sha256: Option<String>,
    pub context_length: Option<u32>,
    pub gpu_layers: Option<u32>,
    pub gpu_model_buffer_mib: Option<f64>,
    pub host_model_buffer_mib: Option<f64>,
    pub prompt_tokens: Option<u32>,
    #[ts(type = "number | null")]
    pub sampled_at_unix_ms: Option<u64>,
}

/// Adapter contract v0.1: full durable generation record for Visual.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HistoryRecord {
    pub generation_id: String,
    pub session_id: String,
    pub prompt: String,
    pub text: String,
    pub state: GenerationState,
    #[ts(type = "string")]
    pub persisted_seq: Sequence,
}

/// Adapter contract v0.1: paginated history page for Visual.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HistoryPage {
    pub entries: Vec<HistoryRecord>,
    pub next_cursor: Option<String>,
}

pub fn typescript_dtos() -> String {
    let mut out = crate::typescript_enums();
    macro_rules! decls {
        ($($ty:ty),+ $(,)?) => {$(
            out.push_str("export ");
            out.push_str(&<$ty as TS>::decl());
            out.push('\n');
        )+};
    }
    decls!(
        RegistrationMode,
        GenerateParams,
        CancelGenerationParams,
        CancellationOutcome,
        CancelGenerationResult,
        LoadParams,
        RegisterParams,
        SettingsPatch,
        CreateSessionParams,
        ReadGenerationParams,
        ReadHistoryParams,
        HistoryEntry,
        Command,
        OperationRequest,
        StructuredError,
        OperationStatus,
        Delta,
        Snapshot,
        MetricSample,
        Capability,
        StatusResult,
        GpuInfo,
        HardwarePassport,
        PerformanceSnapshot,
        HistoryRecord,
        HistoryPage
    );
    out
}
