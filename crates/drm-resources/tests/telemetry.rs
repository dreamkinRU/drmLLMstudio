use drm_resources::telemetry::{
    EvidenceQuality, MetricUnit, PowerMode, TelemetryCollector, TelemetryHistory,
    TelemetryProvider, TelemetrySample, CPU_LOAD, CPU_TEMPERATURE, GPU_LOAD, GPU_TEMPERATURE,
    RAM_AVAILABLE, RAM_USED, VRAM_AVAILABLE, VRAM_USED,
};

struct FakeProvider {
    cpu_load: Option<f64>,
    cpu_temp: Option<f64>,
    gpu_load: Option<f64>,
    gpu_temp: Option<f64>,
    ram_total: Option<u64>,
    ram_available: Option<u64>,
    vram_total: Option<u64>,
    vram_available: Option<u64>,
    gpu_ids: Vec<String>,
}

impl FakeProvider {
    fn full() -> Self {
        Self {
            cpu_load: Some(42.5),
            cpu_temp: Some(65.0),
            gpu_load: Some(87.0),
            gpu_temp: Some(72.5),
            ram_total: Some(16 * 1024 * 1024 * 1024),
            ram_available: Some(8 * 1024 * 1024 * 1024),
            vram_total: Some(8 * 1024 * 1024 * 1024),
            vram_available: Some(4 * 1024 * 1024 * 1024),
            gpu_ids: vec!["gpu0".into()],
        }
    }

    fn no_sensors() -> Self {
        Self {
            cpu_load: None,
            cpu_temp: None,
            gpu_load: None,
            gpu_temp: None,
            ram_total: None,
            ram_available: None,
            vram_total: None,
            vram_available: None,
            gpu_ids: vec![],
        }
    }
}

impl TelemetryProvider for FakeProvider {
    fn sample_cpu_load_percent(&self) -> Option<f64> {
        self.cpu_load
    }
    fn sample_cpu_temperature_celsius(&self) -> Option<f64> {
        self.cpu_temp
    }
    fn sample_gpu_load_percent(&self, _device_id: &str) -> Option<f64> {
        self.gpu_load
    }
    fn sample_gpu_temperature_celsius(&self, _device_id: &str) -> Option<f64> {
        self.gpu_temp
    }
    fn sample_ram_bytes(&self) -> (Option<u64>, Option<u64>) {
        (self.ram_total, self.ram_available)
    }
    fn sample_vram_bytes(&self, _device_id: &str) -> (Option<u64>, Option<u64>) {
        (self.vram_total, self.vram_available)
    }
    fn gpu_device_ids(&self) -> Vec<String> {
        self.gpu_ids.clone()
    }
    fn source_name(&self) -> &str {
        "fake"
    }
}

#[test]
fn measured_samples_carry_value_unit_source_quality_and_device() {
    let mut collector = TelemetryCollector::new(FakeProvider::full(), 64);
    let samples = collector.poll_once();

    let cpu_load = samples.iter().find(|s| s.metric_id == CPU_LOAD).unwrap();
    assert_eq!(cpu_load.value, Some(42.5));
    assert_eq!(cpu_load.unit, MetricUnit::Percent);
    assert_eq!(cpu_load.quality, EvidenceQuality::Measured);
    assert_eq!(cpu_load.source, "fake");
    assert_eq!(cpu_load.device_id, None);
    assert!(cpu_load.timestamp_unix_ms > 0);

    let cpu_temp = samples
        .iter()
        .find(|s| s.metric_id == CPU_TEMPERATURE)
        .unwrap();
    assert_eq!(cpu_temp.value, Some(65.0));
    assert_eq!(cpu_temp.unit, MetricUnit::Celsius);

    let gpu_load = samples.iter().find(|s| s.metric_id == GPU_LOAD).unwrap();
    assert_eq!(gpu_load.value, Some(87.0));
    assert_eq!(gpu_load.device_id.as_deref(), Some("gpu0"));

    let gpu_temp = samples
        .iter()
        .find(|s| s.metric_id == GPU_TEMPERATURE)
        .unwrap();
    assert_eq!(gpu_temp.value, Some(72.5));
    assert_eq!(gpu_temp.unit, MetricUnit::Celsius);
}

#[test]
fn ram_and_vram_bytes_are_derived_without_fabrication() {
    let mut collector = TelemetryCollector::new(FakeProvider::full(), 64);
    let samples = collector.poll_once();

    let ram_used = samples.iter().find(|s| s.metric_id == RAM_USED).unwrap();
    assert_eq!(ram_used.value, Some(8.0 * 1024.0 * 1024.0 * 1024.0));
    assert_eq!(ram_used.unit, MetricUnit::Bytes);

    let ram_avail = samples
        .iter()
        .find(|s| s.metric_id == RAM_AVAILABLE)
        .unwrap();
    assert_eq!(ram_avail.value, Some(8.0 * 1024.0 * 1024.0 * 1024.0));

    let vram_used = samples.iter().find(|s| s.metric_id == VRAM_USED).unwrap();
    assert_eq!(vram_used.value, Some(4.0 * 1024.0 * 1024.0 * 1024.0));
    assert_eq!(vram_used.device_id.as_deref(), Some("gpu0"));

    let vram_avail = samples
        .iter()
        .find(|s| s.metric_id == VRAM_AVAILABLE)
        .unwrap();
    assert_eq!(vram_avail.value, Some(4.0 * 1024.0 * 1024.0 * 1024.0));
}

#[test]
fn absent_sensors_report_unknown_never_fabricated_values() {
    let mut collector = TelemetryCollector::new(FakeProvider::no_sensors(), 64);
    let samples = collector.poll_once();

    let cpu_load = samples.iter().find(|s| s.metric_id == CPU_LOAD).unwrap();
    assert_eq!(cpu_load.value, None);
    assert_eq!(cpu_load.quality, EvidenceQuality::Unknown);

    let cpu_temp = samples
        .iter()
        .find(|s| s.metric_id == CPU_TEMPERATURE)
        .unwrap();
    assert_eq!(cpu_temp.value, None);
    assert_eq!(cpu_temp.quality, EvidenceQuality::Unknown);

    let ram_used = samples.iter().find(|s| s.metric_id == RAM_USED).unwrap();
    assert_eq!(ram_used.value, None);
    assert_eq!(ram_used.quality, EvidenceQuality::Unknown);

    assert!(!samples.iter().any(|s| s.metric_id == GPU_LOAD));
}

#[test]
fn history_ring_buffer_evicts_oldest_beyond_capacity() {
    let mut history = TelemetryHistory::new(3);
    for i in 0..5 {
        let s = TelemetrySample::measured(CPU_LOAD, i as f64, MetricUnit::Percent, "test", None)
            .unwrap();
        history.push(s);
    }
    assert_eq!(history.len(), 3);
    let range = history.range(CPU_LOAD, None, 10);
    assert_eq!(range.len(), 3);
    assert_eq!(range[0].value, Some(4.0));
    assert_eq!(range[2].value, Some(2.0));
}

#[test]
fn stale_samples_are_detected_and_marked_in_snapshot() {
    let mut history = TelemetryHistory::with_stale_threshold(16, 0);
    let s = TelemetrySample::measured(CPU_LOAD, 50.0, MetricUnit::Percent, "test", None).unwrap();
    history.push(s);

    std::thread::sleep(std::time::Duration::from_millis(2));

    assert!(history.is_stale(CPU_LOAD, None));
    let snapshot = history.snapshot();
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].quality, EvidenceQuality::Stale);
    assert_eq!(snapshot[0].value, Some(50.0));
}

#[test]
fn fresh_samples_are_not_marked_stale() {
    let mut history = TelemetryHistory::with_stale_threshold(16, 60_000);
    let s = TelemetrySample::measured(CPU_LOAD, 50.0, MetricUnit::Percent, "test", None).unwrap();
    history.push(s);

    assert!(!history.is_stale(CPU_LOAD, None));
    let snapshot = history.snapshot();
    assert_eq!(snapshot[0].quality, EvidenceQuality::Measured);
}

#[test]
fn missing_metric_is_stale_by_definition() {
    let history = TelemetryHistory::new(16);
    assert!(history.is_stale(CPU_TEMPERATURE, None));
}

#[test]
fn power_modes_define_polling_intervals() {
    assert_eq!(PowerMode::Performance.polling_interval_ms(), 100);
    assert_eq!(PowerMode::Balanced.polling_interval_ms(), 500);
    assert_eq!(PowerMode::PowerSaver.polling_interval_ms(), 2_000);

    let mut collector = TelemetryCollector::new(FakeProvider::full(), 64);
    assert_eq!(collector.power_mode(), PowerMode::Balanced);
    assert_eq!(collector.polling_interval_ms(), 500);

    collector.set_power_mode(PowerMode::PowerSaver);
    assert_eq!(collector.polling_interval_ms(), 2_000);
}

#[test]
fn snapshot_deduplicates_to_latest_per_metric_and_device() {
    let mut collector = TelemetryCollector::new(FakeProvider::full(), 64);
    collector.poll_once();
    collector.poll_once();

    let snapshot = collector.history().snapshot();
    let cpu_load_count = snapshot.iter().filter(|s| s.metric_id == CPU_LOAD).count();
    assert_eq!(cpu_load_count, 1);

    let gpu_load_count = snapshot.iter().filter(|s| s.metric_id == GPU_LOAD).count();
    assert_eq!(gpu_load_count, 1);
}

#[test]
fn invalid_samples_are_rejected() {
    assert!(TelemetrySample::measured("", 1.0, MetricUnit::Percent, "test", None).is_err());
    assert!(TelemetrySample::measured(CPU_LOAD, 1.0, MetricUnit::Percent, "", None).is_err());
    assert!(
        TelemetrySample::measured(CPU_LOAD, f64::NAN, MetricUnit::Percent, "test", None).is_err()
    );
    assert!(
        TelemetrySample::measured(CPU_LOAD, f64::INFINITY, MetricUnit::Percent, "test", None)
            .is_err()
    );
    assert!(
        TelemetrySample::measured(CPU_LOAD, 1.0, MetricUnit::Percent, "test", Some("")).is_err()
    );
}

#[test]
fn evidence_quality_and_unit_have_stable_wire_names() {
    assert_eq!(EvidenceQuality::Measured.as_str(), "measured");
    assert_eq!(EvidenceQuality::Estimated.as_str(), "estimated");
    assert_eq!(EvidenceQuality::Unknown.as_str(), "unknown");
    assert_eq!(EvidenceQuality::Stale.as_str(), "stale");
    assert_eq!(MetricUnit::Percent.as_str(), "percent");
    assert_eq!(MetricUnit::Celsius.as_str(), "celsius");
    assert_eq!(MetricUnit::Bytes.as_str(), "bytes");
}

#[test]
fn collector_accumulates_history_across_polls() {
    let mut collector = TelemetryCollector::new(FakeProvider::full(), 64);
    collector.poll_once();
    collector.poll_once();
    collector.poll_once();

    let range = collector.history().range(CPU_LOAD, None, 10);
    assert_eq!(range.len(), 3);
}

#[test]
fn unknown_quality_samples_keep_none_value_through_snapshot() {
    let mut collector = TelemetryCollector::new(FakeProvider::no_sensors(), 64);
    collector.poll_once();

    let snapshot = collector.history().snapshot();
    let cpu_temp = snapshot
        .iter()
        .find(|s| s.metric_id == CPU_TEMPERATURE)
        .unwrap();
    assert_eq!(cpu_temp.value, None);
    assert_eq!(cpu_temp.quality, EvidenceQuality::Unknown);
}
