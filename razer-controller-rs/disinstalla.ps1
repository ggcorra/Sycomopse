# Rimuove l'app installata per l'utente corrente.
# Le impostazioni (settings.json) restano nella cartella di installazione.

$ErrorActionPreference = "Stop"

$installDir = Join-Path $env:LOCALAPPDATA "Programs\RazerController"
$shortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Razer Viper V3 Controller.lnk"

if (Test-Path $shortcutPath) {
    Remove-Item -LiteralPath $shortcutPath -Force
}

foreach ($file in @("Razer Viper V3 Controller.exe", "app_icon.ico")) {
    $path = Join-Path $installDir $file
    if (Test-Path $path) {
        Remove-Item -LiteralPath $path -Force
    }
}

Write-Host "Rimozione completata. L'app non compare più nella ricerca di Windows."
if (Test-Path (Join-Path $installDir "settings.json")) {
    Write-Host "Impostazioni conservate in: $installDir"
}
