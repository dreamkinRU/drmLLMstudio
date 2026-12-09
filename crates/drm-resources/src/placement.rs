//! Conservative manual placement planner. Inputs must come from measured
//! engine metadata and fresh device observations, not guessed VRAM capacity.
use crate::{Budget, Request};

const MAX_LAYERS: usize = 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Footprint {
    /// Actual estimated bytes for each offloadable layer, in model order.
    pub layers: Vec<u64>,
    /// Non-layer weights, context/KV, scratch and host overhead.
    pub host_fixed_bytes: u64,
    /// Device-side KV, scratch, context and other non-layer allocations.
    pub device_fixed_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceEvidence {
    pub id: String,
    pub software: bool,
    /// Must be device backend available budget, never DXGI total dedicated bytes.
    pub available_bytes: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManualProfile {
    pub gpu_layers: usize,
    pub ram_headroom: u64,
    pub vram_headroom: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlacementPlan {
    pub cpu_layers: usize,
    pub gpu_layers: usize,
    pub request: Request,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlanError {
    Invalid,
    Overflow,
    MissingRamEvidence,
    MissingGpuEvidence,
    UnknownGpu,
    Insufficient,
}

fn sum(values: &[u64]) -> Result<u64, PlanError> {
    values.iter().try_fold(0u64, |total, n| {
        total.checked_add(*n).ok_or(PlanError::Overflow)
    })
}

/// No automatic reduction in layer count or quality. Host reserve deliberately
/// retains the full layer footprint until measured staging/mmap behavior proves
/// a smaller safe bound. GPU receives the last N layer estimates, not equal-size
/// guesses. ResourceGovernor must still atomically admit the returned request.
pub fn plan(
    footprint: &Footprint,
    profile: &ManualProfile,
    available_ram: Option<u64>,
    device: Option<&DeviceEvidence>,
    policy: &Budget,
) -> Result<PlacementPlan, PlanError> {
    let count = footprint.layers.len();
    if count == 0
        || count > MAX_LAYERS
        || profile.gpu_layers > count
        || footprint.layers.contains(&0)
        || (profile.gpu_layers == 0 && device.is_some())
    {
        return Err(PlanError::Invalid);
    }
    let host = sum(&footprint.layers)?
        .checked_add(footprint.host_fixed_bytes)
        .ok_or(PlanError::Overflow)?;
    let ram_limit = available_ram
        .ok_or(PlanError::MissingRamEvidence)?
        .saturating_sub(profile.ram_headroom)
        .min(policy.ram_bytes);
    if host > ram_limit {
        return Err(PlanError::Insufficient);
    }
    let cpu_layers = count - profile.gpu_layers;
    let gpu = if profile.gpu_layers == 0 {
        None
    } else {
        let device = device.ok_or(PlanError::MissingGpuEvidence)?;
        if device.software || device.id.is_empty() || device.id.len() > 128 {
            return Err(PlanError::Invalid);
        }
        let allowed = policy
            .vram_bytes
            .get(&device.id)
            .ok_or(PlanError::UnknownGpu)?;
        let available = device
            .available_bytes
            .ok_or(PlanError::MissingGpuEvidence)?;
        let limit = available
            .saturating_sub(profile.vram_headroom)
            .min(*allowed);
        let bytes = sum(&footprint.layers[cpu_layers..])?
            .checked_add(footprint.device_fixed_bytes)
            .ok_or(PlanError::Overflow)?;
        if bytes > limit {
            return Err(PlanError::Insufficient);
        }
        Some((device.id.clone(), bytes))
    };
    Ok(PlacementPlan {
        cpu_layers,
        gpu_layers: profile.gpu_layers,
        request: Request {
            ram_bytes: host,
            gpu,
        },
    })
}
