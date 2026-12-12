@echo off
rem Chiude con forza l'app anche quando gira come amministratore.
rem Doppio click: Windows chiede l'elevazione, poi il processo viene terminato.

net session >nul 2>&1
if not %errorlevel%==0 (
    powershell -NoProfile -Command "Start-Process -Verb RunAs -FilePath '%~f0'"
    exit /b
)

taskkill /F /IM "Razer-Viper-V3-Controller.exe"
if errorlevel 1 (
    echo.
    echo L'app non era in esecuzione.
) else (
    echo.
    echo Processo terminato. Ora puoi sostituire il file .exe.
)
echo.
pause
