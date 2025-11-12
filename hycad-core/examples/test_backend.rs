// Test graphics backend selection
use hycad_core::CadRenderer;

#[tokio::main]
async fn main() {
    env_logger::init();
    
    println!("=== Graphics Backend Test ===\n");
    
    // Show platform-specific default
    #[cfg(target_os = "windows")]
    let platform_default = "DirectX 12";
    #[cfg(target_os = "linux")]
    let platform_default = "Vulkan";
    #[cfg(target_os = "macos")]
    let platform_default = "Metal";
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    let platform_default = "Primary (auto-select)";
    
    let backend_env = std::env::var("WGPU_BACKEND")
        .unwrap_or_else(|_| format!("{} (platform default)", platform_default));
    
    println!("Platform: {}", std::env::consts::OS);
    println!("Backend configuration: {}", backend_env);
    println!("\nPlatform defaults:");
    println!("  - Windows : DirectX 12");
    println!("  - Linux   : Vulkan");
    println!("  - macOS   : Metal");
    println!("\nAvailable backends:");
    println!("  - dx12    : DirectX 12 (Windows)");
    println!("  - vulkan  : Vulkan (cross-platform)");
    println!("  - metal   : Metal (macOS/iOS)");
    println!("  - gl      : OpenGL (compatibility)");
    println!("  - primary : Auto-select best backend");
    println!("  - all     : Try all backends\n");
    
    println!("To change backend, set WGPU_BACKEND environment variable:");
    println!("  Windows: set WGPU_BACKEND=vulkan");
    println!("  Linux:   export WGPU_BACKEND=vulkan\n");
    
    match CadRenderer::new().await {
        Ok(_renderer) => {
            println!("✓ Renderer created successfully!");
            println!("  Check the INFO log above to see which backend was selected");
        }
        Err(e) => {
            eprintln!("\n✗ Failed to create renderer: {}", e);
            eprintln!("  Try a different backend with WGPU_BACKEND environment variable");
            std::process::exit(1);
        }
    }
    
    println!("\n=== Backend test completed successfully! ===");
}
