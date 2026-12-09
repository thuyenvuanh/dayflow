# Builds the Dayflow installer with Inno Setup (OPS-4).
#   pwsh scripts/build-installer.ps1 -Version 0.2.0 -Exe target/release/dayflow.exe `
#        -Licenses dist/THIRD_PARTY_LICENSES.html -OutDir dist
# Uses the Inno Setup on the machine (windows-latest ships 6.7.x); needs 6.7 or newer.
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Licenses,
    [Parameter(Mandatory)] [string] $OutDir
)
$ErrorActionPreference = 'Stop'

$iscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) { throw 'Inno Setup (ISCC.exe) not found; install Inno Setup 6.7+ or 7' }

$innoVersion = [version](Get-Item $iscc).VersionInfo.ProductVersion.Split(' ')[0]
Write-Host "Inno Setup $innoVersion at $iscc"
if ($innoVersion -lt [version]'6.7') { throw "Inno Setup $innoVersion is too old; need 6.7+" }

# VERSIONINFO needs a numeric version: 0.2.0-rc.1 -> 0.2.0
$numVersion = ($Version -split '-')[0]

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$script = Join-Path $PSScriptRoot '..\installer\dayflow.iss'
& $iscc /Qp "/DAppVersion=$Version" "/DAppNumVersion=$numVersion" `
    "/DSourceExe=$((Resolve-Path $Exe).Path)" `
    "/DLicenses=$((Resolve-Path $Licenses).Path)" `
    "/O$((Resolve-Path $OutDir).Path)" $script
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

$setup = Join-Path $OutDir "dayflow-$Version-windows-x64-setup.exe"
if (-not (Test-Path $setup)) { throw "expected $setup" }
Write-Host "Built $setup"
