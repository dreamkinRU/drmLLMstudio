//! Hardware telemetry sampling with explicit evidence quality.
//! No fabricated values: absent sensors report `Unknown`, old data reports `Stale`.
//! Providers are injected; this crate contains no OS-specific code.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CPU_LOAD: &str = "cpu.load";
pub const CPU_TEMPERATURE: &str = "cpu.temperature";
pub const GPU_LOAD: &str = "gpu.load";
pub const GPU_TEMPERATURE: &str = "gpu.temperature";
pub const RAM_USED: &str = "ram.used_bytes";
pub const RAM_AVAILABLE: &str = "ram.available_bytes";
pub const VRAM_USED: &str = "vram.used_bytes";
pub const VRAM_AVAILABLE: &str = "vram.available_bytes";

const MAX_METRIC_ID_LEN: usize = 128;
const MAX_SOURCE_LEN: usize = 128;
const MAX_DEVICE_ID_LEN: usize = 128;
const DEFAULT_STALE_THRESHOLD_MS: u64 = 5_000;
const MAX_HISTORY_CAPACITY: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceQuality {
    Measured,
    Estimated,
    Unknown,
    Stale,
}

impl EvidenceQuality {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Estimated => "estimated",
            Self::Unknown => "unknown",
            Self::Stale => "stale",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetricUnit {
    Percent,
    Celsius,
    Bytes,
}

impl MetricUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Celsius => "celsius",
            Self::Bytes => "bytes",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TelemetrySample {
    pub metric_id: String,
    pub value: Option<f64>,
    pub unit: MetricUnit,
    pub timestamp_unix_ms: u64,
    pub source: String,
    pub quality: EvidenceQuality,
    pub device_id: Option<String>,
}

impl TelemetrySample {
    pub fn measured(
        metric_id: &str,
        value: f64,
        unit: MetricUnit,
        source: &str,
        device_id: Option<&str>,
    ) -> Result<Self, TelemetryError> {
        Self::build(
            metric_id,
            Some(value),
            unit,
            source,
            EvidenceQuality::Measured,
            device_id,
        )
    }

    pub fn unknown(
        metric_id: &str,
        unit: MetricUnit,
        source: &str,
        device_id: Option<&str>,
    ) -> Result<Self, TelemetryError> {
        Self::build(
            metric_id,
            None,
            unit,
            source,
            EvidenceQuality::Unknown,
            device_id,
        )
    }

    fn build(
        metric_id: &str,
        value: Option<f64>,
        unit: MetricUnit,
        source: &str,
        quality: EvidenceQuality,
        device_id: Option<&str>,
    ) -> Result<Self, TelemetryError> {
        if metric_id.is_empty() || metric_id.len() > MAX_METRIC_ID_LEN {
            return Err(TelemetryError::InvalidMetricId);
        }
        if source.is_empty() || source.len() > MAX_SOURCE_LEN {
            return Err(TelemetryError::InvalidSource);
        }
        if let Some(id) = device_id {
            if id.is_empty() || id.len() > MAX_DEVICE_ID_LEN {
                return Err(TelemetryError::InvalidDeviceId);
            }
        }
        if let Some(v) = value {
            if !v.is_finite() {
                return Err(TelemetryError::InvalidValue);
            }
        }
        let timestamp_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Ok(Self {
            metric_id: metric_id.to_string(),
            value,
            unit,
            timestamp_unix_ms,
            source: source.to_string(),
            quality,
            device_id: device_id.map(str::to_string),
        })
    }

    pub fn mark_stale(&mut self) {
        self.quality = EvidenceQuality::Stale;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TelemetryError {
    InvalidMetricId,
    InvalidSource,
    InvalidDeviceId,
    InvalidValue,
    Poisoned,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerMode {
    Performance,
    Balanced,
    PowerSaver,
}

impl PowerMode {
    pub const fn polling_interval_ms(self) -> u64 {
        match self {
            Self::Performance => 100,
            Self::Balanced => 500,
            Self::PowerSaver => 2_000,
        }
    }
}

pub struct TelemetryHistory {
    capacity: usize,
    samples: VecDeque<TelemetrySample>,
    stale_threshold_ms: u64,
}

impl TelemetryHistory {
    pub fn new(capacity: usize) -> Self {
        Self::with_stale_threshold(capacity, DEFAULT_STALE_THRESHOLD_MS)
    }

    pub fn with_stale_threshold(capacity: usize, stale_threshold_ms: u64) -> Self {
        Self {
            capacity: capacity.clamp(1, MAX_HISTORY_CAPACITY),
            samples: VecDeque::new(),
            stale_threshold_ms,
        }
    }

    pub fn push(&mut self, sample: TelemetrySample) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn latest(&self, metric_id: &str, device_id: Option<&str>) -> Option<&TelemetrySample> {
        self.samples
            .iter()
            .rev()
            .find(|s| s.metric_id == metric_id && s.device_id.as_deref() == device_id)
    }

    pub fn range(
        &self,
        metric_id: &str,
        device_id: Option<&str>,
        limit: usize,
    ) -> Vec<&TelemetrySample> {
        self.samples
            .iter()
            .rev()
            .filter(|s| s.metric_id == metric_id && s.device_id.as_deref() == device_id)
            .take(limit)
            .collect()
    }

    pub fn is_stale(&self, metric_id: &str, device_id: Option<&str>) -> bool {
        let Some(sample) = self.latest(metric_id, device_id) else {
            return true;
        };
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        now_ms.saturating_sub(sample.timestamp_unix_ms) > self.stale_threshold_ms
    }

    /// Returns a snapshot of the latest sample per (metric_id, device_id) pair.
    /// Samples older than the stale threshold are marked `Stale`.
    pub fn snapshot(&self) -> Vec<TelemetrySample> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let mut seen: Vec<(String, Option<String>)> = Vec::new();
        let mut out = Vec::new();
        for sample in self.samples.iter().rev() {
            let key = (sample.metric_id.clone(), sample.device_id.clone());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let mut s = sample.clone();
            if now_ms.saturating_sub(s.timestamp_unix_ms) > self.stale_threshold_ms
                && s.quality == EvidenceQuality::Measured
            {
                s.mark_stale();
            }
            out.push(s);
        }
        out
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Injected hardware provider. Returns `None` when a sensor is absent;
/// the collector then records an `Unknown` sample rather than inventing a value.
pub trait TelemetryProvider {
    fn sample_cpu_load_percent(&self) -> Option<f64>;
    fn sample_cpu_temperature_celsius(&self) -> Option<f64>;
    fn sample_gpu_load_percent(&self, device_id: &str) -> Option<f64>;
    fn sample_gpu_temperature_celsius(&self, device_id: &str) -> Option<f64>;
    /// Returns (total_bytes, available_bytes).
    fn sample_ram_bytes(&self) -> (Option<u64>, Option<u64>);
    /// Returns (total_bytes, available_bytes) for the given device.
    fn sample_vram_bytes(&self, device_id: &str) -> (Option<u64>, Option<u64>);
    fn gpu_device_ids(&self) -> Vec<String>;
    fn source_name(&self) -> &str;
}

pub struct TelemetryCollector<P: TelemetryProvider> {
    provider: P,
    history: TelemetryHistory,
    power_mode: PowerMode,
}

impl<P: TelemetryProvider> TelemetryCollector<P> {
    pub fn new(provider: P, history_capacity: usize) -> Self {
        Self {
            provider,
            history: TelemetryHistory::new(history_capacity),
            power_mode: PowerMode::Balanced,
        }
    }

    pub fn set_power_mode(&mut self, mode: PowerMode) {
        self.power_mode = mode;
    }

    pub const fn power_mode(&self) -> PowerMode {
        self.power_mode
    }

    pub fn polling_interval_ms(&self) -> u64 {
        self.power_mode.polling_interval_ms()
    }

    pub fn history(&self) -> &TelemetryHistory {
        &self.history
    }

    /// Performs one polling cycle across all known metrics and devices.
    /// Missing sensors produce `Unknown` samples; nothing is fabricated.
    pub fn poll_once(&mut self) -> Vec<TelemetrySample> {
        let source = self.provider.source_name().to_string();
        let mut out = Vec::new();

        self.push_sample(
            &mut out,
            CPU_LOAD,
            MetricUnit::Percent,
            None,
            self.provider.sample_cpu_load_percent(),
            &source,
        );
        self.push_sample(
            &mut out,
            CPU_TEMPERATURE,
            MetricUnit::Celsius,
            None,
            self.provider.sample_cpu_temperature_celsius(),
            &source,
        );

        for device_id in self.provider.gpu_device_ids() {
            self.push_sample(
                &mut out,
                GPU_LOAD,
                MetricUnit::Percent,
                Some(&device_id),
                self.provider.sample_gpu_load_percent(&device_id),
                &source,
            );
            self.push_sample(
                &mut out,
                GPU_TEMPERATURE,
                MetricUnit::Celsius,
                Some(&device_id),
                self.provider.sample_gpu_temperature_celsius(&device_id),
                &source,
            );

            let (vram_total, vram_available) = self.provider.sample_vram_bytes(&device_id);
            self.push_bytes_sample(
                &mut out,
                VRAM_USED,
                Some(&device_id),
                vram_total
                    .zip(vram_available)
                    .map(|(t, a)| t.saturating_sub(a)),
                &source,
            );
            self.push_bytes_sample(
                &mut out,
                VRAM_AVAILABLE,
                Some(&device_id),
                vram_available,
                &source,
            );
        }

        let (ram_total, ram_available) = self.provider.sample_ram_bytes();
        self.push_bytes_sample(
            &mut out,
            RAM_USED,
            None,
            ram_total
                .zip(ram_available)
                .map(|(t, a)| t.saturating_sub(a)),
            &source,
        );
        self.push_bytes_sample(&mut out, RAM_AVAILABLE, None, ram_available, &source);

        out
    }

    fn push_sample(
        &mut self,
        out: &mut Vec<TelemetrySample>,
        metric_id: &str,
        unit: MetricUnit,
        device_id: Option<&str>,
        value: Option<f64>,
        source: &str,
    ) {
        let sample = match value {
            Some(v) => TelemetrySample::measured(metric_id, v, unit, source, device_id),
            None => TelemetrySample::unknown(metric_id, unit, source, device_id),
        };
        if let Ok(s) = sample {
            self.history.push(s.clone());
            out.push(s);
        }
    }

    fn push_bytes_sample(
        &mut self,
        out: &mut Vec<TelemetrySample>,
        metric_id: &str,
        device_id: Option<&str>,
        value: Option<u64>,
        source: &str,
    ) {
        self.push_sample(
            out,
            metric_id,
            MetricUnit::Bytes,
            device_id,
            value.map(|v| v as f64),
            source,
        );
    }
}
