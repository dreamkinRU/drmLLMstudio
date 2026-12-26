use drm_contracts::{
    dto::{Command, OperationRequest},
    validate_version,
};

const MAX_INPUT: usize = 1024 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Action {
    ReadStatus,
    ReadHardware,
    ReadPerformance,
    RegisterModel,
    LoadModel,
    Generate,
    CancelGeneration,
    PatchSettings,
    CreateSession,
    ReadGeneration,
    ReadHistory,
}

pub(crate) fn action(command: &Command) -> Action {
    match command {
        Command::GetStatus => Action::ReadStatus,
        Command::HardwareSnapshot => Action::ReadHardware,
        Command::PerformanceSnapshot => Action::ReadPerformance,
        Command::RegisterModel(_) => Action::RegisterModel,
        Command::Load(_) => Action::LoadModel,
        Command::Generate(_) => Action::Generate,
        Command::CancelGeneration(_) => Action::CancelGeneration,
        Command::PatchSettings(_) => Action::PatchSettings,
        Command::CreateSession(_) => Action::CreateSession,
        Command::ReadGeneration(_) => Action::ReadGeneration,
        Command::ReadHistory(_) => Action::ReadHistory,
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Scope {
    Global,
    Resource(String),
}

pub(crate) fn scope(command: &Command) -> Scope {
    match command {
        Command::GetStatus | Command::HardwareSnapshot | Command::PerformanceSnapshot => {
            Scope::Global
        }
        Command::RegisterModel(p) => Scope::Resource(p.broker_selection.clone()),
        Command::Load(p) => Scope::Resource(p.artifact_id.clone()),
        Command::Generate(p) => Scope::Resource(p.session_id.clone()),
        Command::CancelGeneration(p) => Scope::Resource(p.session_id.clone()),
        Command::PatchSettings(p) => Scope::Resource(p.scope.clone()),
        Command::CreateSession(p) => Scope::Resource(p.session_id.clone()),
        Command::ReadGeneration(p) => Scope::Resource(p.generation_id.clone()),
        Command::ReadHistory(p) => Scope::Resource(p.session_id.clone()),
    }
}

pub(crate) fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128
}

pub(crate) fn valid(request: &OperationRequest) -> bool {
    if validate_version(&request.contract_version).is_err() || !id(&request.operation_id) {
        return false;
    }
    match &request.request {
        Command::GetStatus | Command::HardwareSnapshot | Command::PerformanceSnapshot => true,
        Command::RegisterModel(p) => id(&p.broker_selection),
        Command::CreateSession(p) => id(&p.session_id),
        Command::ReadGeneration(p) => id(&p.generation_id),
        Command::ReadHistory(p) => {
            id(&p.session_id) && (1..=1024).contains(&p.limit) && p.after.as_deref().is_none_or(id)
        }
        Command::Load(p) => {
            id(&p.artifact_id)
                && id(&p.engine_build_id)
                && id(&p.profile_id)
                && id(&p.plan_revision)
        }
        Command::CancelGeneration(p) => [
            p.session_id.as_str(),
            p.generation_id.as_str(),
            p.stream_epoch.as_str(),
        ]
        .into_iter()
        .all(|value| id(value) && !value.chars().any(char::is_control)),
        Command::Generate(p) => {
            id(&p.session_id)
                && id(&p.instance_id)
                && id(&p.expected_revision)
                && id(&p.profile_id)
                && !p.input.is_empty()
                && p.input.len() <= MAX_INPUT
        }
        Command::PatchSettings(p) => {
            id(&p.scope)
                && id(&p.base_revision)
                && p.max_telemetry_hz.is_some_and(|hz| (1..=60).contains(&hz))
        }
    }
}
