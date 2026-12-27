# Installs Windows File Explorer right-click menu entry for Mab-Compass (NO Admin required)
# Entry appears under HKCU\Software\Classes\*\shell\MabCompassSort

param(
    [string]$ExePath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $candidates = @(
        (Join-Path $PSScriptRoot "..\..\src-tauri\target\release\mab-compass.exe"),
        (Join-Path $PSScriptRoot "..\..\src-tauri\target\debug\mab-compass.exe"),
        (Join-Path $env:LOCALAPPDATA "Mab-Compass\mab-compass.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            $ExePath = (Resolve-Path $c).Path
            break
        }
    }
}

if ([string]::IsNullOrWhiteSpace($ExePath) -or -not (Test-Path $ExePath)) {
    Write-Host "WARNING: mab-compass.exe not found automatically. Pass -ExePath <full_path_to_exe>." -ForegroundColor Yellow
    Write-Host "Example: .\install_context_menu.ps1 -ExePath 'E:\Develop\Mab-Compass\src-tauri\target\release\mab-compass.exe'"
    exit 1
}

$regBase = "HKCU:\Software\Classes\*\shell\MabCompassSort"
$regCmd = "$regBase\command"

New-Item -Path $regBase -Force | Out-Null
Set-ItemProperty -Path $regBase -Name "(Default)" -Value "مرتب‌سازی با Mab-Compass (ویس)"
Set-ItemProperty -Path $regBase -Name "Icon" -Value "`"$ExePath`",0"
Set-ItemProperty -Path $regBase -Name "MultiSelectModel" -Value "Player"

New-Item -Path $regCmd -Force | Out-Null
Set-ItemProperty -Path $regCmd -Name "(Default)" -Value "`"$ExePath`" --context-menu `"%1`""

Write-Host "OK: Installed right-click menu entry 'مرتب‌سازی با Mab-Compass (ویس)' pointing to:" -ForegroundColor Green
Write-Host "    $ExePath"
Write-Host "To remove it later, run: .\uninstall_context_menu.ps1"
