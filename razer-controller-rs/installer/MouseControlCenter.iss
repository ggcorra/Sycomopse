; Installer di Mouse Control Center per Windows 10/11 a 64 bit.
; Installazione per utente corrente, senza permessi di amministratore.
; Compilare con Inno Setup 6: ISCC.exe MouseControlCenter.iss

#define MyAppName "Mouse Control Center"
#define MyAppVersion "2.3.1"
#define MyAppExeName "Mouse-Control-Center.exe"

[Setup]
AppId={{8F4C2B7E-3D61-4A9F-9C2E-5B7D1E6A0C34}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher=ggcorra
VersionInfoVersion=2.3.1.0
VersionInfoProductName={#MyAppName}
VersionInfoDescription=Installazione di {#MyAppName}
DefaultDirName={localappdata}\Programs\MouseControlCenter
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
SetupIconFile=..\assets\app_icon.ico
UninstallDisplayIcon={app}\app_icon.ico
UninstallDisplayName={#MyAppName}
OutputDir=..\dist
OutputBaseFilename=Mouse-Control-Center-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "desktopicon"; Description: "Crea un collegamento sul desktop"; GroupDescription: "Collegamenti:"; Flags: unchecked

[Files]
Source: "..\target\release\mouse-control-center.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\assets\app_icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\settings.json"; DestDir: "{app}"; Flags: onlyifdoesntexist
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\razer-viper-controller.exe"

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app_icon.ico"
Name: "{autoprograms}\Disinstalla {#MyAppName}"; Filename: "{uninstallexe}"; IconFilename: "{app}\app_icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app_icon.ico"; Tasks: desktopicon

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
Type: filesandordirs; Name: "{localappdata}\MouseControlCenter"
Type: filesandordirs; Name: "{userappdata}\RazerViperController"
Type: filesandordirs; Name: "{localappdata}\Programs\RazerController"
Type: files; Name: "{userprograms}\Razer Viper V3 Controller.lnk"
Type: files; Name: "{userdesktop}\Razer Viper V3 Controller.lnk"

[Messages]
ConfirmUninstall=Sei sicuro di voler disinstallare %1? Verranno eliminati anche impostazioni, profili, macro, cache e collegamenti.

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Avvia {#MyAppName}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent
