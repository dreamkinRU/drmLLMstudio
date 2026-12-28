use drm_contracts::{dto::*, Sequence};

#[test]
fn exact_sequence_roundtrip() {
    let sequence: Sequence = "9007199254740993".parse().unwrap();
    let wire = serde_json::to_string(&sequence).unwrap();
    assert_eq!(wire, "\"9007199254740993\"");
    assert_eq!(serde_json::from_str::<Sequence>(&wire).unwrap(), sequence);
    assert!(serde_json::from_str::<Sequence>("9007199254740993").is_err());
}
#[test]
fn unknown_command_is_rejected() {
    let json =
        r#"{"contractVersion":"0.2","operationId":"o1","request":{"command":"system.exec"}}"#;
    assert!(serde_json::from_str::<OperationRequest>(json).is_err());
}
#[test]
fn typed_load_roundtrip() {
    let request = OperationRequest {
        contract_version: "0.2".into(),
        operation_id: "o1".into(),
        request: Command::Load(LoadParams {
            artifact_id: "a".into(),
            engine_build_id: "b".into(),
            profile_id: "p".into(),
            plan_revision: "r".into(),
        }),
    };
    let wire = serde_json::to_string(&request).unwrap();
    assert!(wire.contains("inference.load"));
    assert_eq!(
        serde_json::from_str::<OperationRequest>(&wire).unwrap(),
        request
    );
}
#[test]
fn snapshot_watermark_invariant() {
    let snapshot = Snapshot {
        generation_id: "g".into(),
        stream_epoch: "e".into(),
        through_seq: "1".parse().unwrap(),
        persisted_through_seq: "2".parse().unwrap(),
        text: "a".into(),
        status: drm_contracts::GenerationState::Streaming,
        revision: "r".into(),
    };
    assert!(snapshot.validate().is_err());
}
#[test]
fn generated_projection_includes_dtos() {
    let output = typescript_dtos();
    assert!(output.contains("export type OperationRequest"));
    assert!(output.contains("export type Snapshot"));
    assert!(output.contains("export type PerformanceSnapshot"));
    assert!(output.contains("performance.get_snapshot"));
    assert!(output.contains("inference.generate"));
}

#[test]
fn cancel_generation_typed_roundtrip_and_closed_fields() {
    let request = OperationRequest {
        contract_version: "0.2".into(),
        operation_id: "cancel-1".into(),
        request: Command::CancelGeneration(CancelGenerationParams {
            session_id: "session-a".into(),
            generation_id: "generation-a".into(),
            stream_epoch: "epoch-a".into(),
        }),
    };
    let wire = serde_json::to_string(&request).unwrap();
    assert!(wire.contains("inference.cancel_generation"));
    assert_eq!(
        serde_json::from_str::<OperationRequest>(&wire).unwrap(),
        request
    );
    assert!(serde_json::from_str::<OperationRequest>(
        &wire.replace("\"epoch-a\"", "\"epoch-a\",\"unexpected\":true")
    )
    .is_err());
    let generated = typescript_dtos();
    assert!(generated.contains("export type CancelGenerationParams"));
    assert!(generated.contains("export type CancellationOutcome"));
}

#[test]
fn performance_stage_timings_roundtrip_and_reject_unknown_fields() {
    let snapshot = PerformanceSnapshot {
        model_load_ms: Some(10),
        first_token_ms: Some(15),
        prefill_ms: Some(12),
        decode_ms: Some(20),
        elapsed_ms: Some(32),
        ..PerformanceSnapshot::default()
    };
    let wire = serde_json::to_string(&snapshot).unwrap();
    assert!(wire.contains("\"modelLoadMs\":10"));
    assert!(wire.contains("\"elapsedMs\":32"));
    assert_eq!(
        serde_json::from_str::<PerformanceSnapshot>(&wire).unwrap(),
        snapshot
    );

    let legacy: PerformanceSnapshot = serde_json::from_str("{}").unwrap();
    assert_eq!(legacy.model_load_ms, None);
    assert_eq!(legacy.elapsed_ms, None);

    let mut with_unknown = serde_json::to_value(&snapshot).unwrap();
    with_unknown
        .as_object_mut()
        .unwrap()
        .insert("backendInitMs".into(), 1.into());
    assert!(serde_json::from_value::<PerformanceSnapshot>(with_unknown).is_err());

    let generated = typescript_dtos();
    assert!(generated.contains("modelLoadMs: number | null"));
    assert!(generated.contains("elapsedMs: number | null"));
}
