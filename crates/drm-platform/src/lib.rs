//! Explicit, read-only hardware discovery. No background process scans.
#![deny(unsafe_op_in_unsafe_fn)]
use sysinfo::{Disks, System};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiskCapacity {
    pub kind: String,
    pub total_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GpuAdapter {
    /// DXGI LUID identifies the adapter for the current host session, not across boots.
    pub id: String,
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub software: bool,
    pub dedicated_bytes: Option<u64>,
    /// DXGI LOCAL segment, node 0, current host process only. Not a global free-VRAM metric.
    pub host_local_budget_bytes: Option<u64>,
    pub host_local_usage_bytes: Option<u64>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HardwarePassport {
    pub os: Option<String>,
    pub os_version: Option<String>,
    pub architecture: &'static str,
    pub logical_cpus: Option<usize>,
    pub physical_cores: Option<usize>,
    pub cpu_brand: Option<String>,
    pub cpu_features: Option<Vec<&'static str>>,
    pub ram_total_bytes: Option<u64>,
    pub ram_available_bytes: Option<u64>,
    pub disks: Vec<DiskCapacity>,
    pub disks_truncated: bool,
    /// None means unavailable; Some(empty) means successful enumeration with zero adapters.
    pub gpus: Option<Vec<GpuAdapter>>,
}

fn positive(value: u64) -> Option<u64> {
    (value > 0).then_some(value)
}
fn nonempty(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.to_owned())
}

pub fn ram_snapshot() -> (Option<u64>, Option<u64>) {
    let mut system = System::new();
    system.refresh_memory();
    let total = positive(system.total_memory());
    let available = total.map(|_| system.available_memory());
    (total, available)
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn features() -> Option<Vec<&'static str>> {
    let mut found = Vec::new();
    if std::is_x86_feature_detected!("sse2") {
        found.push("sse2");
    }
    if std::is_x86_feature_detected!("avx") {
        found.push("avx");
    }
    if std::is_x86_feature_detected!("avx2") {
        found.push("avx2");
    }
    if std::is_x86_feature_detected!("fma") {
        found.push("fma");
    }
    if std::is_x86_feature_detected!("avx512f") {
        found.push("avx512f");
    }
    Some(found)
}
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn features() -> Option<Vec<&'static str>> {
    None
}

/// Explicit synchronous probe. Invoke off UI thread. No system names, disk paths or serial numbers.
pub fn discover() -> HardwarePassport {
    let mut system = System::new();
    system.refresh_memory();
    system.refresh_cpu_all();
    let disks = Disks::new_with_refreshed_list();
    let disk_count = disks.iter().count();
    let total = positive(system.total_memory());
    HardwarePassport {
        os: System::name(),
        os_version: System::os_version(),
        architecture: std::env::consts::ARCH,
        logical_cpus: (!system.cpus().is_empty()).then_some(system.cpus().len()),
        physical_cores: system.physical_core_count().filter(|n| *n > 0),
        cpu_brand: system.cpus().first().and_then(|cpu| nonempty(cpu.brand())),
        cpu_features: features(),
        ram_total_bytes: total,
        ram_available_bytes: total.map(|_| system.available_memory()),
        disks: disks
            .iter()
            .take(64)
            .map(|d| DiskCapacity {
                kind: format!("{:?}", d.kind()),
                total_bytes: positive(d.total_space()),
                available_bytes: positive(d.total_space()).map(|_| d.available_space()),
            })
            .collect(),
        disks_truncated: disk_count > 64,
        gpus: discover_gpus(),
    }
}

#[cfg(windows)]
mod dxgi;
#[cfg(windows)]
fn discover_gpus() -> Option<Vec<GpuAdapter>> {
    dxgi::enumerate()
}
#[cfg(not(windows))]
fn discover_gpus() -> Option<Vec<GpuAdapter>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_memory_is_not_zero_capacity() {
        assert_eq!(positive(0), None);
        assert_eq!(positive(32), Some(32));
    }
    #[test]
    fn explicit_probe_has_bounded_returned_disks() {
        let p = discover();
        assert_eq!(p.architecture, std::env::consts::ARCH);
        assert!(p.disks.len() <= 64);
        if let (Some(a), Some(t)) = (p.ram_available_bytes, p.ram_total_bytes) {
            assert!(a <= t);
        }
        let (total, available) = ram_snapshot();
        if let (Some(available), Some(total)) = (available, total) {
            assert!(available <= total);
        }
    }
    #[cfg(not(windows))]
    #[test]
    fn non_windows_gpu_is_unavailable_not_empty() {
        assert!(discover_gpus().is_none());
    }
}

/// Content verification only; not a launch authorization or sandbox proof.
pub mod trust;

/// Opaque Windows account identity. Never log or expose through IPC.
#[derive(Clone, Eq, PartialEq)]
pub struct ProcessPrincipal(String);
impl ProcessPrincipal {
    /// For trusted persistence and equality only.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrincipalError {
    Unavailable,
    InvalidToken,
}

#[cfg(windows)]
mod windows_acl;

/// Obtain the current process account, not an IPC-supplied identity.
pub fn current_process_principal() -> Result<ProcessPrincipal, PrincipalError> {
    #[cfg(windows)]
    {
        windows_acl::current()
    }
    #[cfg(not(windows))]
    {
        Err(PrincipalError::Unavailable)
    }
}

#[cfg(all(test, not(windows)))]
#[test]
fn principal_unavailable_on_non_windows() {
    assert!(matches!(
        current_process_principal(),
        Err(PrincipalError::Unavailable)
    ));
}
