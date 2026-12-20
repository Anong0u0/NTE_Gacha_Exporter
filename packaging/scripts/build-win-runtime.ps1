function Get-PortableCargoArguments {
    param([string]$ProjectRoot)

    $output = Join-Path $ProjectRoot "target\portable"
    return @(
        "--release",
        "--locked",
        "-Zunstable-options",
        "--artifact-dir=$output"
    )
}

function Get-PortableCompiler {
    param([string]$ProjectRoot)

    # The native dependencies and Rust LTO must use the same LLVM major version.
    $version = "20260616"
    $name = "llvm-mingw-$version-ucrt-x86_64"
    $sha256 = "b9b68a4d276e16fa25802aaba458e4638f64b3884c290aaccdc2d87083b6ca35"
    $cache = Join-Path $ProjectRoot "target\toolchains"
    $compiler = Join-Path $cache $name
    if (Test-Path -LiteralPath $compiler -PathType Container) {
        return $compiler
    }

    Write-Host "Installing $name for Windows release builds"
    $stage = Join-Path $cache ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    $zip = Join-Path $stage "$name.zip"
    $url = "https://github.com/mstorsjo/llvm-mingw/releases/download/$version/$name.zip"
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash -ne $sha256) {
        throw "SHA256 mismatch for $name"
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $stage)
    [System.IO.Directory]::Move((Join-Path $stage $name), $compiler)
    Remove-Item -LiteralPath $zip
    [System.IO.Directory]::Delete($stage)
    return $compiler
}

function Invoke-PortableDesktopBuild {
    param([string]$ProjectRoot)

    $desktop = Join-Path $ProjectRoot "apps\desktop"
    Invoke-External -Name "Desktop frontend" -FilePath "bun" -Arguments @("run", "build") -WorkingDirectory $desktop
    $compiler = Get-PortableCompiler -ProjectRoot $ProjectRoot
    $arguments = Get-PortableCargoArguments -ProjectRoot $ProjectRoot
    $linker = Join-Path $ProjectRoot "target\portable\nte-link.exe"
    Invoke-External -Name "Build linker driver" -FilePath "cargo" -Arguments (@("build", "-p", "nte-link") + $arguments) -WorkingDirectory $ProjectRoot
    $flags = @(
        "-Zlocation-detail=none", "-Zmir-opt-level=3", "-Zinline-mir=no",
        "-Ctarget-feature=+crt-static", "-Zunstable-options",
        "-Clinker-flavor=gnu-lld", "-Clink-arg=--gc-sections", "-Clink-arg=--icf=safe"
    )
    $cflags = @(
        "-Os", "-flto=full", "-ffunction-sections", "-fdata-sections",
        "-DWEBP_REDUCE_SIZE", "-DWEBP_DISABLE_STATS", "-DWEBP_NEAR_LOSSLESS=0", "-DWEBP_REDUCE_CSP"
    )
    $environment = @{
        PATH = "$compiler\bin;$env:PATH"
        NTE_LLVM_MINGW = $compiler
        CC_x86_64_pc_windows_gnullvm = "x86_64-w64-mingw32-clang"
        CXX_x86_64_pc_windows_gnullvm = "x86_64-w64-mingw32-clang++"
        AR_x86_64_pc_windows_gnullvm = "llvm-ar"
        CFLAGS_x86_64_pc_windows_gnullvm = $cflags -join " "
        CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $linker
        CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS = $flags -join " "
    }
    $previous = @{}
    try {
        foreach ($key in $environment.Keys) {
            $previous[$key] = [Environment]::GetEnvironmentVariable($key)
            [Environment]::SetEnvironmentVariable($key, $environment[$key])
        }
        $build = @("build") + $arguments + @(
            "-p", "nte-gacha-exporter-desktop", "--bin", "nte-gacha-exporter-desktop",
            "--features", "portable",
            "--target=x86_64-pc-windows-gnullvm",
            "-Zbuild-std=std,panic_unwind",
            "-Zbuild-std-features=panic-unwind,optimize_for_size"
        )
        Invoke-External -Name "Portable desktop and CLI" -FilePath "cargo" -Arguments $build -WorkingDirectory $ProjectRoot
    }
    finally {
        foreach ($key in $previous.Keys) {
            [Environment]::SetEnvironmentVariable($key, $previous[$key])
        }
    }
}

function Invoke-PortableToolsBuild {
    param([string]$ProjectRoot)

    $arguments = Get-PortableCargoArguments -ProjectRoot $ProjectRoot
    # Only the desktop and CLI recover panics in worker threads.
    $build = @("build") + $arguments + @(
        "-p", "nte-portable", "-p", "nte-pack", "--target=host-tuple",
        "-Zbuild-std=std,panic_abort", "-Zbuild-std-features=optimize_for_size",
        "-Zpanic-immediate-abort", "--config=profile.release.panic='immediate-abort'",
        "--config=target.x86_64-pc-windows-msvc.rustflags=['-Zlocation-detail=none','-Zmir-opt-level=3']"
    )
    Invoke-External -Name "Portable tools build" -FilePath "cargo" -Arguments $build -WorkingDirectory $ProjectRoot
}

function Get-PortableRuntime {
    param([string]$TargetRelease)

    $launcher = Join-Path $TargetRelease "nte-gacha-exporter.exe"
    # The portable build runs both the CLI and the desktop in one executable.
    $files = [ordered]@{
        "nte-gacha-exporter.exe" = $launcher
        "nte-gacha-exporter-cli.exe" = Join-Path $TargetRelease "nte-gacha-exporter-desktop.exe"
        "app\nte-gacha-exporter-desktop.exe" = $launcher
        "app\nte-gacha-exporter-updater.exe" = Join-Path $TargetRelease "nte-gacha-exporter-updater.exe"
    }
    foreach ($path in $files.Values) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "Portable artifact missing: $path"
        }
    }
    return $files
}

function Copy-PortableRuntime {
    param([System.Collections.IDictionary]$Runtime, [string]$ReleaseRoot)

    foreach ($item in $Runtime.GetEnumerator()) {
        Copy-Item -LiteralPath $item.Value -Destination (Join-Path $ReleaseRoot $item.Key)
    }
}
