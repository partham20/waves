; Waves installer (Inno Setup 6). Built by .github/workflows/rust.yml:
;   iscc /DAppVersion=0.2.0 /DSourceDir=dist\Waves /DOutputDir=installer packaging\windows\waves.iss
; Installs for the current user only, so no administrator prompt, and
; yt-dlp can update itself in place.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\Waves"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\installer"
#endif

[Setup]
AppId={{6A0C3E1B-5B7E-4C55-9D0A-57A7E5F0A1C9}
AppName=Waves
AppVersion={#AppVersion}
AppPublisher=Waves
AppPublisherURL=https://github.com/partham20/waves
DefaultDirName={localappdata}\Programs\Waves
DefaultGroupName=Waves
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#OutputDir}
OutputBaseFilename=Waves-Setup-{#AppVersion}
SetupIconFile=waves.ico
UninstallDisplayIcon={app}\Waves.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "openwith"; Description: "Add Waves to ""Open with"" for music and video files"; GroupDescription: "Files:"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Waves"; Filename: "{app}\Waves.exe"
Name: "{userdesktop}\Waves"; Filename: "{app}\Waves.exe"; Tasks: desktopicon

[Registry]
; "Open with Waves" for common music and video types (current user only).
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Waves"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\shell\open\command"; ValueType: string; ValueData: """{app}\Waves.exe"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\Waves.exe\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mp3\OpenWithList\Waves.exe"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.flac\OpenWithList\Waves.exe"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.m4a\OpenWithList\Waves.exe"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithList\Waves.exe"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithList\Waves.exe"; Flags: uninsdeletekey; Tasks: openwith

[Run]
Filename: "{app}\Waves.exe"; Description: "Start Waves now"; Flags: nowait postinstall skipifsilent
