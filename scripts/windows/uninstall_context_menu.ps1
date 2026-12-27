# Removes Windows File Explorer right-click menu entry for Mab-Compass (NO Admin required)

$ErrorActionPreference = "Stop"

$regBase = "HKCU:\Software\Classes\*\shell\MabCompassSort"
if (Test-Path $regBase) {
    Remove-Item -Path $regBase -Recurse -Force
    Write-Host "OK: Removed right-click menu entry 'MabCompassSort'." -ForegroundColor Green
} else {
    Write-Host "INFO: Context menu entry 'MabCompassSort' was not installed." -ForegroundColor Yellow
}
