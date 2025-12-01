use std::io::Result;

fn main() -> Result<()> {
    // 确保 generated 目录存在
    std::fs::create_dir_all("src/generated")?;
    
    // 编译 protobuf 文件
    prost_build::Config::new()
        .out_dir("src/generated")
        .compile_protos(&["../proto/collaboration.proto"], &["../proto/"])?;
    
    // 告诉 cargo 当 proto 文件变化时重新编译
    println!("cargo:rerun-if-changed=../proto/collaboration.proto");
    
    Ok(())
}
