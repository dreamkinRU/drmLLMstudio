//! Read-only engine device enumeration. No model or arbitrary program loading.
//! Run only on a trusted engineering machine; not GPU inference acceptance.
#[cfg(feature = "vulkan")]
fn main() -> std::process::ExitCode {
    use drm_llama_native::{NativeBackend, Placement, Profile};
    use llama_cpp_2::{list_llama_ggml_backend_devices, LlamaBackendDeviceType};
    use std::process::ExitCode;
    if std::env::args_os().count() != 1 {
        return ExitCode::from(2);
    }
    let engine = match NativeBackend::initialize() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("backend initialization failed: {error:?}");
            return ExitCode::from(1);
        }
    };
    let mut count = 0;
    for device in list_llama_ggml_backend_devices() {
        if !device.backend.eq_ignore_ascii_case("vulkan")
            || !matches!(
                device.device_type,
                LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu
            )
        {
            continue;
        }
        let profile = Profile {
            placement: Placement::Vulkan {
                device_index: device.index,
                layers: 1,
            },
            context: 256,
            batch: 64,
            threads: 2,
            output_tokens: 24,
        };
        if engine.model_params(profile).is_err() {
            eprintln!("Vulkan device {:?} rejected", device.name);
            continue;
        }
        println!("device.index={} backend={:?} name={:?} description={:?} total_bytes={} reported_free_bytes={}",
            device.index, device.backend, device.name, device.description,
            device.memory_total, device.memory_free);
        count += 1;
    }
    if count == 0 || !engine.gpu_offload_available() {
        eprintln!("vulkan.device=unavailable; no CPU fallback");
        return ExitCode::from(3);
    }
    println!("vulkan.devices={count}");
    println!("vulkan.probe=pass; enumeration only; inference not run");
    ExitCode::SUCCESS
}

#[cfg(not(feature = "vulkan"))]
fn main() {
    eprintln!("Vulkan feature required");
    std::process::exit(2);
}
