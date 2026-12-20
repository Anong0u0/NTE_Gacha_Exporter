[CmdletBinding()]
param(
    [switch]$ChecksOnly,
    [switch]$SkipInstall,
    [Alias("SkipTauriBuild")][switch]$SkipBuild,
    [switch]$SkipPortableStage,
    [switch]$SkipSmoke,
    [switch]$AllowGnuRust,
    [string]$TagName = "",
    [string]$AssetsPackZip = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$scriptDir = Split-Path -Parent $PSCommandPath
. (Join-Path $scriptDir "scripts\build-win-common.ps1")
. (Join-Path $scriptDir "scripts\build-win-portable.ps1")

Assert-WindowsHost

$projectRoot = (Resolve-Path (Join-Path $scriptDir "..")).Path
$desktopRoot = Join-Path $projectRoot "apps\desktop"
$desktopVersion = Read-WorkspaceVersion -Path (Join-Path $projectRoot "Cargo.toml")
$normalizedTagName = Normalize-TagName -Value $TagName
Assert-TagMatchesVersion -Tag $normalizedTagName -Version $desktopVersion
if ([string]::IsNullOrWhiteSpace($normalizedTagName)) {
    $normalizedTagName = "v$desktopVersion"
}
$isPrerelease = Test-PrereleaseVersion -Version $desktopVersion

Write-Step "Native Windows release environment"
Write-Host "Repo: $projectRoot"
Write-Ok "version -> $desktopVersion"
Write-Ok "tag -> $normalizedTagName"
$requiredCommands = @()
$needsBun = $ChecksOnly -or (-not $SkipInstall) -or (-not $SkipBuild)
$needsRust = $ChecksOnly -or (-not $SkipBuild)
if ($needsBun) {
    $requiredCommands += @("bun", "node")
}
if ($needsRust) {
    $requiredCommands += @("cargo", "rustc")
}
foreach ($name in $requiredCommands) {
    Assert-Command -Name $name
}
if ($needsRust) {
    Assert-RustHost
}

if ($ChecksOnly) {
    Write-Ok "ChecksOnly complete. Native Windows release toolchain looks usable."
    return
}

if (-not $SkipInstall) {
    Invoke-External -Name "bun install" -FilePath "bun" -Arguments @("install", "--frozen-lockfile") -WorkingDirectory $desktopRoot
}

if (-not $SkipBuild) {
    Invoke-PortableDesktopBuild -ProjectRoot $projectRoot
    Invoke-PortableToolsBuild -ProjectRoot $projectRoot
}

$portableRoot = $null
if (-not $SkipPortableStage) {
    $portableRoot = New-PortableStage -ProjectRoot $projectRoot -Version $desktopVersion -TagName $normalizedTagName -IsPrerelease $isPrerelease -AssetsPackZip $AssetsPackZip
}

if (-not $SkipSmoke) {
    if ($null -eq $portableRoot) {
        throw "Smoke requires portable stage. Remove -SkipPortableStage or pass -SkipSmoke."
    }
    Invoke-PortableRunSmoke -ReleaseRoot $portableRoot -Version $desktopVersion
}

Write-Ok "Windows release package complete."
