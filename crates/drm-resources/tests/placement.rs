use drm_resources::placement::{plan, DeviceEvidence, Footprint, ManualProfile, PlanError};
use drm_resources::{Budget, ResourceGovernor};
use std::collections::BTreeMap;

fn footprint() -> Footprint {
    Footprint {
        layers: vec![10, 20, 40],
        host_fixed_bytes: 10,
        device_fixed_bytes: 5,
    }
}
fn profile(gpu_layers: usize) -> ManualProfile {
    ManualProfile {
        gpu_layers,
        ram_headroom: 10,
        vram_headroom: 5,
    }
}
fn budget() -> Budget {
    Budget {
        ram_bytes: 100,
        vram_bytes: BTreeMap::from([("gpu".into(), 80)]),
    }
}
fn gpu() -> DeviceEvidence {
    DeviceEvidence {
        id: "gpu".into(),
        software: false,
        available_bytes: Some(80),
    }
}

#[test]
fn manual_hybrid_plan_reserves_actual_last_layers_and_host_staging() {
    let plan = plan(
        &footprint(),
        &profile(2),
        Some(100),
        Some(&gpu()),
        &budget(),
    )
    .unwrap();
    assert_eq!(plan.cpu_layers, 1);
    assert_eq!(plan.gpu_layers, 2);
    assert_eq!(plan.request.ram_bytes, 80);
    assert_eq!(plan.request.gpu, Some(("gpu".into(), 65)));
    let governor = ResourceGovernor::new(budget()).unwrap();
    let _reservation = governor.reserve(plan.request).unwrap();
}

#[test]
fn missing_or_insufficient_gpu_evidence_never_falls_back_to_cpu() {
    let mut device = gpu();
    device.available_bytes = None;
    assert_eq!(
        plan(
            &footprint(),
            &profile(2),
            Some(100),
            Some(&device),
            &budget()
        ),
        Err(PlanError::MissingGpuEvidence)
    );
    device.available_bytes = Some(60);
    assert_eq!(
        plan(
            &footprint(),
            &profile(2),
            Some(100),
            Some(&device),
            &budget()
        ),
        Err(PlanError::Insufficient)
    );
    device.available_bytes = Some(80);
    device.software = true;
    assert_eq!(
        plan(
            &footprint(),
            &profile(2),
            Some(100),
            Some(&device),
            &budget()
        ),
        Err(PlanError::Invalid)
    );
}

#[test]
fn cpu_only_requires_real_ram_evidence_and_respects_headroom() {
    assert_eq!(
        plan(&footprint(), &profile(0), None, None, &budget()),
        Err(PlanError::MissingRamEvidence)
    );
    assert_eq!(
        plan(&footprint(), &profile(0), Some(89), None, &budget()),
        Err(PlanError::Insufficient)
    );
    assert!(plan(&footprint(), &profile(0), Some(90), None, &budget()).is_ok());
}

#[test]
fn overflowing_footprint_is_rejected() {
    let mut input = footprint();
    input.layers = vec![u64::MAX, 1];
    assert_eq!(
        plan(&input, &profile(0), Some(u64::MAX), None, &budget()),
        Err(PlanError::Overflow)
    );
}
