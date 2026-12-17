# Rimuove Mouse Control Center: app, impostazioni, profili, macro, cache e collegamenti.
# Rimuove anche l'installazione storica "Razer Viper V3 Controller".

$ErrorActionPreference = "Stop"

$installDir = Join-Path $env:LOCALAPPDATA "Programs\MouseControlCenter"
$oldInstallDir = Join-Path $env:LOCALAPPDATA "Programs\RazerController"
$dataDir = Join-Path $env:LOCALAPPDATA "MouseControlCenter"
$legacySettingsDir = Join-Path $env:APPDATA "RazerViperController"

# Ferma l'app se e aperta.
Get-Process -Name "Mouse-Control-Center", "mouse-control-center", "razer-viper-controller", "Razer Viper V3 Controller" -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue

# Usa l'uninstaller ufficiale, se presente.
$uninstaller = Join-Path $installDir "unins000.exe"
if (Test-Path -LiteralPath $uninstaller) {
    Start-Process -FilePath $uninstaller -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait
}

# Rimuove cartelle e file rimasti.
foreach ($dir in @($installDir, $oldInstallDir, $dataDir, $legacySettingsDir)) {
    if (Test-Path -LiteralPath $dir) {
        Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$desktop = [Environment]::GetFolderPath("Desktop")
$shortcuts = @(
    (Join-Path $startMenu "Mouse Control Center.lnk"),
    (Join-Path $startMenu "Disinstalla Mouse Control Center.lnk"),
    (Join-Path $startMenu "Razer Viper V3 Controller.lnk"),
    (Join-Path $desktop "Mouse Control Center.lnk"),
    (Join-Path $desktop "Razer Viper V3 Controller.lnk")
)
foreach ($shortcut in $shortcuts) {
    if (Test-Path -LiteralPath $shortcut) {
        Remove-Item -LiteralPath $shortcut -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "Rimozione completata: app, impostazioni, profili, macro, cache e collegamenti eliminati."
