use std::path::PathBuf;
use std::{env, fs};

fn main() {
    if env::var("PROFILE").as_deref() == Ok("release") {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        println!("cargo:rerun-if-changed=../dist/index.html");
        let page = fs::read("../dist/index.html").expect("run bun run build in apps/desktop first");
        fs::write(out.join("index.deflate"), nte_pack::deflate(&page)).unwrap();
    }
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let gnullvm = env::var("CARGO_CFG_TARGET_ABI").as_deref() == Ok("llvm");
    if gnullvm {
        link_windows_runtime();
    }
    if cfg!(feature = "portable") && env::var("PROFILE").as_deref() == Ok("release") {
        // Keep the GUI and networking DLLs off the standalone CLI startup path.
        let flag = if gnullvm {
            "--delayload="
        } else {
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
            "/DELAYLOAD:"
        };
        for lib in [
            "user32", "shell32", "ole32", "comctl32", "gdi32", "dwmapi", "shlwapi", "bcrypt",
            "advapi32", "oleaut32", "iphlpapi", "rasapi32", "ws2_32", "tdh",
        ] {
            println!("cargo:rustc-link-arg-bins={flag}{lib}.dll");
        }
    }
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_winres::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("CompanyName", "nte-gacha-exporter")
        .set("ProductName", "NTE Gacha Exporter")
        .set("FileDescription", "NTE Gacha Exporter")
        .set_manifest(include_str!("app.manifest"))
        .compile()
        .expect("build Windows resources");
}

// Rust uses the smaller LLVM unwind tables. The static WebView2 loader uses
// the Visual C++ runtime, so use its startup code and one shared system UCRT.
fn link_windows_runtime() {
    println!("cargo:rerun-if-env-changed=NTE_LLVM_MINGW");
    println!("cargo:rerun-if-changed=../../../tools/nte-link/src");
    let link = find_msvc_tools::find("x86_64-pc-windows-msvc", "link.exe").expect("MSVC linker");
    let libraries = link
        .get_envs()
        .find(|(key, _)| key.eq_ignore_ascii_case("LIB"))
        .and_then(|(_, value)| value.map(ToOwned::to_owned))
        .or_else(|| env::var_os("LIB"))
        .expect("MSVC library paths");
    for dir in env::split_paths(&libraries).filter(|p| !p.as_os_str().is_empty()) {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
    let llvm = env::var("NTE_LLVM_MINGW").expect("LLVM MinGW toolchain directory");
    println!("cargo:rustc-link-search=native={llvm}/x86_64-w64-mingw32/lib");
    println!("cargo:rustc-link-arg-bins=--Xlink=-nodefaultlib:libucrt");
    println!("cargo:rustc-link-arg-bins=--entry=mainCRTStartup");
    if cfg!(feature = "portable") {
        println!("cargo:rustc-link-arg-bins=--subsystem=console");
    }
}
