// Bindings must use the selected device ABI. Only consumers that opt in need libclang.
fn main() {
    #[cfg(feature = "ndk-bindings")]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("ohos") {
        generate();
    }
}
#[cfg(feature = "ndk-bindings")]
fn generate() {
    use std::{env, path::PathBuf};
    for key in [
        "OHOS_SDK_NATIVE",
        "OHOS_NDK_HOME",
        "OHOS_NDK_HEADERS",
        "OHOS_NDK_LIBS",
        "LIBCLANG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let root = env::var_os("OHOS_SDK_NATIVE")
        .or_else(|| env::var_os("OHOS_NDK_HOME"))
        .map(PathBuf::from)
        .expect("Set OHOS_SDK_NATIVE to the OpenHarmony native SDK directory");
    let abi = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "aarch64-linux-ohos",
        "arm" => "arm-linux-ohos",
        "x86_64" => "x86_64-linux-ohos",
        other => panic!("Unsupported OHOS architecture: {other}"),
    };
    let sysroot = root.join("sysroot");
    let include = sysroot.join("usr/include");
    let headers = env::var("OHOS_NDK_HEADERS")
        .unwrap_or_else(|_| "deviceinfo.h,hilog/log.h,filemanagement/fileio/oh_fileio.h".into());
    let mut builder = bindgen::Builder::default()
        .clang_arg(format!("--target={abi}"))
        .clang_arg(format!("--sysroot={}", sysroot.display()))
        .clang_arg(format!("-I{}", include.join(abi).display()))
        .clang_arg(format!("-I{}", include.display()))
        .clang_arg("-x")
        .clang_arg("c")
        .generate_comments(false)
        .layout_tests(false)
        .derive_debug(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()));
    for name in headers.split(',').map(str::trim) {
        assert!(
            std::path::Path::new(name)
                .components()
                .all(|p| matches!(p, std::path::Component::Normal(_)))
                && name.ends_with(".h"),
            "Expected a header name under sysroot/usr/include"
        );
        let header = include.join(name);
        assert!(header.is_file(), "Missing header {}", header.display());
        builder = builder.header(header.display().to_string());
    }
    let libraries = env::var("OHOS_NDK_LIBS")
        .unwrap_or_else(|_| "deviceinfo_ndk.z,hilog_ndk.z,ohfileio".into());
    for name in libraries
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        assert!(
            name.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)),
            "Invalid system library name"
        );
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    builder
        .generate()
        .expect("Unable to generate OHOS NDK bindings")
        .write_to_file(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ndk.rs"))
        .unwrap();
}
