# Smoke test for the Dayflow installer (OPS-4): silent install, check what it
# wrote, silent uninstall, check it is gone and user data is kept.
#   pwsh scripts/test-installer.ps1 -Setup dist/dayflow-0.2.0-windows-x64-setup.exe
# Changes the current user's profile: run it on a CI runner or a throwaway VM.
param([Parameter(Mandatory)] [string] $Setup)
$ErrorActionPreference = 'Stop'

$appId = '{E99596D7-7D32-4076-BC0F-D9F87A591A44}_is1'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Dayflow'
$exe = Join-Path $installDir 'dayflow.exe'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId"
$configDir = Join-Path $env:APPDATA 'Dayflow\config'
$config = Join-Path $configDir 'config.toml'

function Check($ok, $what) {
    if (-not $ok) { throw "FAIL: $what" }
    Write-Host "ok: $what"
}

function Run($file, $arguments) {
    $p = Start-Process -FilePath $file -ArgumentList $arguments -Wait -PassThru
    return $p.ExitCode
}

# Fake user data that a silent uninstall must keep.
New-Item -ItemType Directory -Force -Path $configDir | Out-Null
Set-Content -Path $config -Value '# smoke test'

$code = Run (Resolve-Path $Setup).Path @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=autostart', '/LOG=install.log')
Check ($code -eq 0) "setup exit code 0 (got $code)"
Check (Test-Path $exe) "dayflow.exe in $installDir"
Check (Test-Path (Join-Path $installDir 'THIRD_PARTY_LICENSES.html')) 'THIRD_PARTY_LICENSES.html installed'
Check (Test-Path $uninstallKey) 'uninstall entry under HKCU (per-user)'
$run = (Get-ItemProperty -Path $runKey -Name Dayflow -ErrorAction SilentlyContinue).Dayflow
Check ($run -eq "`"$exe`" --minimized") "autostart value is `"$run`""
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Dayflow.lnk'
Check (Test-Path $lnk) 'Start menu shortcut'

# The uninstaller relies on this flag never failing and never opening a window.
$code = Run $exe @('--forget-credentials')
Check ($code -eq 0) "dayflow.exe --forget-credentials exit code 0 (got $code)"

# Upgrade over the top without the autostart task must drop the Run value.
$code = Run (Resolve-Path $Setup).Path @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=', '/LOG=upgrade.log')
Check ($code -eq 0) "reinstall exit code 0 (got $code)"
$run = (Get-ItemProperty -Path $runKey -Name Dayflow -ErrorAction SilentlyContinue).Dayflow
Check ($null -eq $run) 'autostart value removed when the task is off'

$uninstaller = Join-Path $installDir 'unins000.exe'
$code = Run $uninstaller @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
Check ($code -eq 0) "uninstall exit code 0 (got $code)"
# The uninstaller copies itself to %TEMP% and returns early; wait for it.
for ($i = 0; $i -lt 30 -and (Test-Path $installDir); $i++) { Start-Sleep -Seconds 1 }
Check (-not (Test-Path $installDir)) 'install dir removed'
Check (-not (Test-Path $uninstallKey)) 'uninstall entry removed'
Check (-not (Test-Path $lnk)) 'Start menu shortcut removed'
Check (Test-Path $config) 'silent uninstall keeps user config'

Remove-Item -Recurse -Force (Join-Path $env:APPDATA 'Dayflow')
Write-Host 'installer smoke test passed'
