use std::io::Result;

fn main() -> Result<()> {
    // 确保 generated 目录存在
    std::fs::create_dir_all("src/generated")?;

    // Allow skipping protoc when generated files already exist (e.g., CI or sandboxed tests)
    if std::env::var("HYCAD_SKIP_PROTOC").is_ok() {
        println!("cargo:warning=Skipping protoc invocation (HYCAD_SKIP_PROTOC set)");
        println!("cargo:rerun-if-env-changed=HYCAD_SKIP_PROTOC");
        println!("cargo:rerun-if-env-changed=PROTOC");
        return Ok(());
    }

    // Use vendored protoc if no system protoc is configured
    if std::env::var("PROTOC").is_err() {
        if let Ok(protoc_path) = protoc_bin_vendored::protoc_bin_path() {
            unsafe {
                std::env::set_var("PROTOC", protoc_path);
            }
        }
    }

    // 编译 protobuf 文件
    prost_build::Config::new()
        .out_dir("src/generated")
        .compile_protos(&["../proto/collaboration.proto"], &["../proto/"])?;

    // 告诉 cargo 当 proto 文件变化时重新编译
    println!("cargo:rerun-if-changed=../proto/collaboration.proto");
    println!("cargo:rerun-if-env-changed=PROTOC");

    Ok(())
}
