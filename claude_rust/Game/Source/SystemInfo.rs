#![allow(dead_code)]

use wgpu::{AdapterInfo, Backend, DeviceType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowQuality {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub gpu_name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
    pub cpu_threads: usize,
    pub recommended_shadow_quality: ShadowQuality,
}

impl SystemInfo {
    pub fn from_adapter(info: &AdapterInfo) -> Self {
        let backend = match info.backend {
            Backend::Dx12 => "DX12",
            Backend::Vulkan => "Vulkan",
            Backend::Metal => "Metal",
            Backend::Gl => "OpenGL",
            Backend::BrowserWebGpu => "WebGPU",
            Backend::Empty => "Empty",
        }
        .to_string();

        let device_type = match info.device_type {
            DeviceType::DiscreteGpu => "Discrete GPU",
            DeviceType::IntegratedGpu => "Integrated GPU",
            DeviceType::VirtualGpu => "Virtual GPU",
            DeviceType::Cpu => "CPU",
            DeviceType::Other => "Other",
        }
        .to_string();

        let recommended_shadow_quality = match info.device_type {
            DeviceType::DiscreteGpu => ShadowQuality::High,
            DeviceType::IntegratedGpu => ShadowQuality::Medium,
            _ => ShadowQuality::Low,
        };

        Self {
            gpu_name: info.name.clone(),
            backend,
            device_type,
            driver: info.driver.clone(),
            cpu_threads: rayon::current_num_threads(),
            recommended_shadow_quality,
        }
    }
}
