#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "portable")),
    windows_subsystem = "windows"
)]

fn main() {
    // The portable launcher starts this console executable without a console.
    #[cfg(all(windows, feature = "portable"))]
    if std::env::var_os("NTE_GACHA_EXPORTER_LAUNCHER").is_none()
        || !std::env::args_os()
            .nth(1)
            .is_some_and(|arg| arg == "--desktop")
    {
        nte_gacha_exporter_cli::run();
    }
    nte_gacha_exporter_desktop_lib::run()
}

#[cfg(all(windows, target_abi = "llvm"))]
#[link(name = "WebView2LoaderStatic", kind = "static")]
#[link(name = "libcmt", kind = "static")]
#[link(name = "libcpmt", kind = "static")]
#[link(name = "libvcruntime", kind = "static")]
#[link(name = "ucrt", kind = "static")]
#[link(name = "delayimp", kind = "static")]
unsafe extern "C" {}
