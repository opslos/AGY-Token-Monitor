<#
.SYNOPSIS
    Build and package AGY Token Monitor for Windows (x64).
.DESCRIPTION
    Compiles the Rust + GPUI release binary (windows subsystem, no console window),
    stages a portable directory, and creates dist/AgyTokenMonitor-1.2.0-windows-x64.zip.
.PARAMETER SkipTests
    Skip running `cargo test` before building the release binary.
.PARAMETER Offline
    Pass `--offline` to Cargo commands.
#>
[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$Offline
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$WindowsDir = Split-Path -Parent $ScriptDir
$ProjectRoot = Split-Path -Parent $WindowsDir
$ManifestPath = Join-Path $WindowsDir "Cargo.toml"
$AppName = "AgyTokenMonitor"
$Version = "1.2.0"

function Ensure-MsvcEnvironment {
    if (Get-Command link.exe -ErrorAction SilentlyContinue) {
        return
    }

    $candidates = @()
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        if ($vsPath) {
            $candidates += (Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat")
        }
    }
    $candidates += "F:\vstools\VC\Auxiliary\Build\vcvars64.bat"
    $candidates += "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    $candidates += "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"

    $vcvars = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $vcvars) {
        throw "MSVC linker (link.exe) not found and no vcvars64.bat located. Install Visual Studio Build Tools with C++ workload."
    }

    Write-Host "Loading MSVC environment from $vcvars ..." -ForegroundColor Cyan
    $envDump = cmd /c "`"$vcvars`" >nul && set"
    foreach ($line in $envDump) {
        if ($line -match "^([^=]+)=(.*)$") {
            [System.Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], "Process")
        }
    }
}

Ensure-MsvcEnvironment

$cargoExtra = @()
if ($Offline) {
    $cargoExtra += "--offline"
}

if (-not $SkipTests) {
    Write-Host "Running workspace tests..." -ForegroundColor Cyan
    & cargo test --manifest-path $ManifestPath @cargoExtra
    if ($LASTEXITCODE -ne 0) {
        throw "cargo test failed with exit code $LASTEXITCODE"
    }
}

Write-Host "Building $AppName (release)..." -ForegroundColor Cyan
& cargo build --release --manifest-path $ManifestPath @cargoExtra
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed with exit code $LASTEXITCODE"
}

$ReleaseBin = Join-Path $WindowsDir "target\release\agy-win.exe"
if (-not (Test-Path $ReleaseBin)) {
    throw "Release binary not found at $ReleaseBin"
}

$DistDir = Join-Path $ProjectRoot "dist"
$StageDir = Join-Path $DistDir "$AppName-$Version-windows-x64"
$ZipPath = Join-Path $DistDir "$AppName-$Version-windows-x64.zip"

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $StageDir) {
    Remove-Item -Recurse -Force $StageDir
}
if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}

New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
$TargetExe = Join-Path $StageDir "$AppName.exe"
Copy-Item $ReleaseBin $TargetExe

$LicenseSrc = Join-Path $ProjectRoot "LICENSE"
if (Test-Path $LicenseSrc) {
    Copy-Item $LicenseSrc (Join-Path $StageDir "LICENSE")
}

Write-Host "Creating portable zip $ZipPath ..." -ForegroundColor Cyan
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

$BinInfo = Get-Item $TargetExe
$ZipInfo = Get-Item $ZipPath
$BinMB = [Math]::Round($BinInfo.Length / 1MB, 2)
$ZipMB = [Math]::Round($ZipInfo.Length / 1MB, 2)

Write-Host ""
Write-Host "Build complete:" -ForegroundColor Green
Write-Host "  Binary : $TargetExe ($BinMB MB, $($BinInfo.Length) bytes)"
Write-Host "  Archive: $ZipPath ($ZipMB MB, $($ZipInfo.Length) bytes)"
