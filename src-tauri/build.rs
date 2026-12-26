use std::path::Path;

/// what the linker needs of libmpv.
fn linked_file(target_os: &str) -> &'static str {
    match target_os {
        "windows" => "mpv.lib",
        "macos" => "libmpv.2.dylib",
        _ => "libmpv.so.2",
    }
}

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("libs/mpv");
    let library = libs.join(linked_file(&target_os));
    if !library.exists() {
        panic!("\n[!] {} is missing. Please run: npm run setup:libs\n", library.display());
    }

    // an installed app has it in its own folder
    let is_developing = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    if is_developing && target_os != "windows" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", libs.display());
    }

    match target_os.as_str() {
        "macos" => {
            println!("cargo:rustc-link-arg={}", library.display());
            cc::Build::new().file("native/macos_vk.m").flag("-fobjc-arc").compile("magnolia_vk");
            println!("cargo:rustc-link-lib=framework=AppKit");
            println!("cargo:rustc-link-lib=framework=QuartzCore");
            println!("cargo:rerun-if-changed=native/macos_vk.m");
        }
        "windows" => {
            println!("cargo:rustc-link-search=native={}", libs.display());
            println!("cargo:rustc-link-lib=mpv");
        }
        _ => {
            for library in ["libmpv.so.2", "libvulkan.so.1"] {
                println!("cargo:rustc-link-arg={}", libs.join(library).display());
            }
            // unlike the newer runpath, this also applies to what the libraries themselves need
            println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags");
            println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib/magnolia");
        }
    }

    println!("cargo:rerun-if-changed=libs/mpv");
    tauri_build::build();
}
