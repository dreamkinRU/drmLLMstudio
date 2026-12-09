//! Narrow Windows-only read-only DXGI adapter. FFI calls require native validation.
use super::GpuAdapter;
use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_ERROR_NOT_FOUND, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
};

pub(super) fn enumerate() -> Option<Vec<GpuAdapter>> {
    // SAFETY: typed Windows COM factory creation; no caller-provided pointer or library path.
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let mut adapters = Vec::new();
    for index in 0..64 {
        // SAFETY: factory is a live owned COM interface; index bounded; result owns reference.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => return Some(adapters),
            Err(_) => return None, // partial enumeration is not complete evidence
        };
        // SAFETY: live adapter interface; windows-rs initializes the result on success.
        let desc = unsafe { adapter.GetDesc1() }.ok()?;
        let end = desc
            .Description
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(desc.Description.len());
        let local = adapter.cast::<IDXGIAdapter3>().ok().and_then(|v3| {
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            // SAFETY: live IDXGIAdapter3, writable initialized output struct valid for call.
            unsafe { v3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }
                .ok()
                .map(|_| (info.Budget, info.CurrentUsage))
        });
        adapters.push(GpuAdapter {
            id: format!(
                "dxgi:{:08x}:{:08x}",
                desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart
            ),
            name: String::from_utf16_lossy(&desc.Description[..end]),
            vendor_id: desc.VendorId,
            device_id: desc.DeviceId,
            software: desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
            dedicated_bytes: Some(desc.DedicatedVideoMemory as u64),
            host_local_budget_bytes: local.map(|x| x.0),
            host_local_usage_bytes: local.map(|x| x.1),
        });
    }
    None // more than limit or incomplete enumeration; fail honestly rather than truncate silently
}
