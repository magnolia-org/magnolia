//! whether the gpu can draw onto a wayland surface, and creating the surface mpv draws into.

use ash::khr::wayland_surface;
use ash::vk;
use std::ffi::{c_char, c_void};

unsafe extern "system" {
    // of the loader next to libmpv
    fn vkGetInstanceProcAddr(instance: vk::Instance, name: *const c_char) -> vk::PFN_vkVoidFunction;
}

/// what libplacebo needs at least.
const MIN_VERSION: u32 = vk::API_VERSION_1_2;

/// drivers that draw on the cpu only count when `allow_software` is set, since opengl is a better
/// choice then.
pub fn can_present(display: *mut c_void, allow_software: bool) -> bool {
    match find_gpu(display, allow_software) {
        Ok(found) => found,
        Err(e) => {
            log::info!("vulkan can't be used: {e}");
            false
        }
    }
}

fn find_gpu(display: *mut c_void, allow_software: bool) -> Result<bool, vk::Result> {
    let entry = unsafe {
        ash::Entry::from_static_fn(ash::StaticFn { get_instance_proc_addr: vkGetInstanceProcAddr })
    };
    let app = vk::ApplicationInfo::default().api_version(MIN_VERSION);
    let extensions = [vk::KHR_SURFACE_NAME.as_ptr(), vk::KHR_WAYLAND_SURFACE_NAME.as_ptr()];
    let info = vk::InstanceCreateInfo::default().application_info(&app).enabled_extension_names(&extensions);
    unsafe {
        let instance = entry.create_instance(&info, None)?;
        let wayland = wayland_surface::Instance::new(&entry, &instance);
        let found = instance.enumerate_physical_devices().map(|gpus| {
            gpus.into_iter().any(|gpu| {
                let properties = instance.get_physical_device_properties(gpu);
                let queues = instance.get_physical_device_queue_family_properties(gpu).len() as u32;
                properties.api_version >= MIN_VERSION
                    && (allow_software || properties.device_type != vk::PhysicalDeviceType::CPU)
                    && (0..queues).any(|queue| {
                        wayland.get_physical_device_wayland_presentation_support(gpu, queue, &mut *display.cast())
                    })
            })
        });
        instance.destroy_instance(None);
        found
    }
}

/// `instance` and `get_proc_addr` are vulkan's, as mpv hands them over.
///
/// # Safety
/// all pointers have to be valid.
pub unsafe fn create_surface(
    instance: *mut c_void,
    get_proc_addr: *mut c_void,
    display: *mut c_void,
    surface: *mut c_void,
) -> Result<vk::SurfaceKHR, vk::Result> {
    let get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr = std::mem::transmute(get_proc_addr);
    let entry = ash::Entry::from_static_fn(ash::StaticFn { get_instance_proc_addr });
    let instance = ash::Instance::load(entry.static_fn(), vk::Handle::from_raw(instance as u64));
    let info = vk::WaylandSurfaceCreateInfoKHR::default().display(display.cast()).surface(surface.cast());
    wayland_surface::Instance::new(&entry, &instance).create_wayland_surface(&info, None)
}
