// Same shader compiler and Vulkan target as ATLAS.
use std::{env, path::PathBuf, process::Command};

fn main() {
    let source = "third_party/tiny_nedo/hem.comp";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-env-changed=GLSLC");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("hem.spv");
    let result = Command::new(env::var_os("GLSLC").unwrap_or_else(|| "glslc".into()))
        .args(["--target-env=vulkan1.3", "-O", "-Werror", source, "-o"])
        .arg(output)
        .status()
        .expect("install glslc or specify GLSLC");
    assert!(result.success(), "could not compile {source}");
}
