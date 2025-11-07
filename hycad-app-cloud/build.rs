use std::process::Command;

fn main() {
    // Only run wasm-pack build for wasm32 target
    if std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default() == "wasm32" {
        println!("cargo:rerun-if-changed=src/");
        println!("cargo:rerun-if-changed=Cargo.toml");
        
        // Run wasm-pack to generate JavaScript bindings
        let output = Command::new("wasm-pack")
            .args(&[
                "build",
                "--target", "web",
                "--out-dir", "pkg",
                "--dev", // Use --dev for development builds
            ])
            .output();
            
        match output {
            Ok(output) => {
                if !output.status.success() {
                    println!("cargo:warning=wasm-pack build failed");
                    println!("cargo:warning=stdout: {}", String::from_utf8_lossy(&output.stdout));
                    println!("cargo:warning=stderr: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            Err(e) => {
                println!("cargo:warning=Failed to run wasm-pack: {}", e);
                println!("cargo:warning=Make sure wasm-pack is installed: cargo install wasm-pack");
            }
        }
    }
}