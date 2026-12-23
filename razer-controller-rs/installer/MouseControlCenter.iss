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
VersionInfoDescription=Setup - {#MyAppName}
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
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "portuguese"; MessagesFile: "compiler:Languages\Portuguese.isl"

[CustomMessages]
english.CreateDesktopIcon=Create a desktop shortcut
italian.CreateDesktopIcon=Crea un collegamento sul desktop
german.CreateDesktopIcon=Verknüpfung auf dem Desktop erstellen
french.CreateDesktopIcon=Créer un raccourci sur le Bureau
spanish.CreateDesktopIcon=Crea un acceso directo en el escritorio
portuguese.CreateDesktopIcon=Criar um atalho na área de trabalho
english.AdditionalIcons=Icons:
italian.AdditionalIcons=Collegamenti:
german.AdditionalIcons=Symbole:
french.AdditionalIcons=Icônes :
spanish.AdditionalIcons=Iconos:
portuguese.AdditionalIcons=Ícones:
english.UninstallShortcut=Uninstall %1
italian.UninstallShortcut=Disinstalla %1
german.UninstallShortcut=%1 deinstallieren
french.UninstallShortcut=Désinstaller %1
spanish.UninstallShortcut=Desinstalar %1
portuguese.UninstallShortcut=Desinstalar %1
english.RunApp=Launch %1
italian.RunApp=Avvia %1
german.RunApp=%1 starten
french.RunApp=Lancer %1
spanish.RunApp=Iniciar %1
portuguese.RunApp=Iniciar %1

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\mouse-control-center.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\assets\app_icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\settings.json"; DestDir: "{app}"; Flags: onlyifdoesntexist
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\razer-viper-controller.exe"

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app_icon.ico"
Name: "{autoprograms}\{cm:UninstallShortcut,{#MyAppName}}"; Filename: "{uninstallexe}"; IconFilename: "{app}\app_icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app_icon.ico"; Tasks: desktopicon

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
Type: filesandordirs; Name: "{localappdata}\MouseControlCenter"
Type: filesandordirs; Name: "{userappdata}\RazerViperController"
Type: filesandordirs; Name: "{localappdata}\Programs\RazerController"
Type: files; Name: "{userprograms}\Razer Viper V3 Controller.lnk"
Type: files; Name: "{userdesktop}\Razer Viper V3 Controller.lnk"

[Messages]
english.ConfirmUninstall=Are you sure you want to uninstall %1? Settings, profiles, macros, cache and shortcuts will also be deleted.
italian.ConfirmUninstall=Sei sicuro di voler disinstallare %1? Verranno eliminati anche impostazioni, profili, macro, cache e collegamenti.
german.ConfirmUninstall=Möchten Sie %1 wirklich deinstallieren? Einstellungen, Profile, Makros, Cache und Verknüpfungen werden ebenfalls gelöscht.
french.ConfirmUninstall=Voulez-vous vraiment désinstaller %1 ? Les paramètres, profils, macros, cache et raccourcis seront aussi supprimés.
spanish.ConfirmUninstall=¿Seguro que quieres desinstalar %1? También se eliminarán los ajustes, perfiles, macros, caché y accesos directos.
portuguese.ConfirmUninstall=Tem certeza de que deseja desinstalar o %1? As configurações, perfis, macros, cache e atalhos também serão excluídos.

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:RunApp,{#MyAppName}}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent
