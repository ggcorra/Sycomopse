# Installa "Razer Viper V3 Controller" per l'utente corrente.
# Crea il collegamento nel menu Start: l'app compare nella ricerca di Windows.
# Non richiede permessi di amministratore.

$ErrorActionPreference = "Stop"

$root = $PSScriptRoot
$repo = Split-Path -Parent $root
$exe = Join-Path $root "target\release\razer-viper-controller.exe"
$gnuExe = Join-Path $root "target\x86_64-pc-windows-gnu\release\razer-viper-controller.exe"
if ((-not (Test-Path $exe)) -and (Test-Path $gnuExe)) {
    $exe = $gnuExe
}

if (-not (Test-Path $exe)) {
    Write-Host "Compilazione della versione release in corso..."
    Push-Location $root
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "Compilazione fallita. Controlla l'output di cargo."
        }
    }
    finally {
        Pop-Location
    }
}

$installDir = Join-Path $env:LOCALAPPDATA "Programs\RazerController"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

$targetExe = Join-Path $installDir "Razer Viper V3 Controller.exe"
Copy-Item -LiteralPath $exe -Destination $targetExe -Force

# Copia le impostazioni solo alla prima installazione.
$settingsSource = Join-Path $repo "settings.json"
$settingsTarget = Join-Path $installDir "settings.json"
if ((Test-Path $settingsSource) -and (-not (Test-Path $settingsTarget))) {
    Copy-Item -LiteralPath $settingsSource -Destination $settingsTarget
}

# Icona del collegamento.
$iconSource = Join-Path $repo "app_icon.ico"
$iconTarget = Join-Path $installDir "app_icon.ico"
if (Test-Path $iconSource) {
    Copy-Item -LiteralPath $iconSource -Destination $iconTarget -Force
}

$startDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
New-Item -ItemType Directory -Force -Path $startDir | Out-Null
$shortcutPath = Join-Path $startDir "Razer Viper V3 Controller.lnk"

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $targetExe
$shortcut.WorkingDirectory = $installDir
$shortcut.Description = "Razer Viper V3 HyperSpeed Control Center"
if (Test-Path $iconTarget) {
    $shortcut.IconLocation = "$iconTarget,0"
}
$shortcut.Save()

Write-Host ""
Write-Host "Installazione completata."
Write-Host "App:          $targetExe"
Write-Host "Collegamento: $shortcutPath"
Write-Host ""
Write-Host "Apri la ricerca di Windows e digita: Razer"
