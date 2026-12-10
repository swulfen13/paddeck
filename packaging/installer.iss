; Inno-Setup-Skript für PadDeck
; Bauen (macht die Release-Pipeline):
;   iscc /DAppVersion=0.8.0 packaging\installer.iss
; Erwartet die fertige EXE unter dist\PadDeck.exe
#ifndef AppVersion
  #define AppVersion "0.8.0"
#endif
#define AppName "PadDeck"
#define AppExe "PadDeck.exe"

[Setup]
AppId={{4F7B1C2E-9A3D-4E61-8B5C-2D7E9F0A6C13}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=PadDeck
AppPublisherURL=https://github.com/swulfen13/paddeck
AppSupportURL=https://github.com/swulfen13/paddeck/issues
DefaultDirName={localappdata}\Programs\PadDeck
DefaultGroupName=PadDeck
DisableProgramGroupPage=yes
; keine Administratorrechte nötig
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=PadDeck-Setup-{#AppVersion}
SetupIconFile=..\companion\assets\paddeck.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no
LicenseFile=..\LICENSE
ShowLanguageDialog=yes

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
german.Extra=Zusätzlich:
english.Extra=Additional:
german.Desktop=Verknüpfung auf dem Desktop
english.Desktop=Shortcut on the desktop
german.Autostart=Mit Windows starten (läuft unauffällig im Hintergrund)
english.Autostart=Start with Windows (runs quietly in the background)
german.StartNow=PadDeck jetzt starten (zeigt den QR-Code fürs iPad)
english.StartNow=Start PadDeck now (shows the QR code for your iPad)

[Tasks]
Name: "desktopicon"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Extra}"
Name: "autostart"; Description: "{cm:Autostart}"; GroupDescription: "{cm:Extra}"

[Files]
Source: "..\dist\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#AppName}"; ValueData: """{app}\{#AppExe}"" --background"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
; beim ersten Start öffnet PadDeck selbst das Dashboard mit dem QR-Code
Filename: "{app}\{#AppExe}"; Description: "{cm:StartNow}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im {#AppExe}"; Flags: runhidden; RunOnceId: "KillApp"

[UninstallDelete]
; Einstellungen, Code, Spotify-Anmeldung und das Sprachmodell liegen neben der EXE
Type: files; Name: "{app}\paddeck-token.txt"
Type: files; Name: "{app}\assistant.json"
Type: files; Name: "{app}\spotify.json"
Type: filesandordirs; Name: "{app}\models"
