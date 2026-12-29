; The installer for Windows, for one user and without asking for administrator. installer.ps1 calls it.
[Setup]
; It is what tells an update from another program: it never changes.
AppId={{6C2B6E0B-5B0F-4B7E-9C39-0A6B1D5E7F42}
AppName=Bruh Native
AppVersion={#Version}
AppVerName=Bruh Native {#Version}
AppPublisher=Crhistian Cornejo
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Bruh Native
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.18362
WizardStyle=modern
SetupIconFile=Bruh.ico
UninstallDisplayIcon={app}\bruh-native.exe
OutputBaseFilename=Bruh-Native-{#Version}-windows-x64
Compression=lzma2/max
SolidCompression=yes
; He lives on the desktop, so an update nearly always finds him open.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#From}\bruh-native.exe"; DestDir: "{app}"; Flags: ignoreversion
; Only when it is not published apart: then Bruh brings it himself.
Source: "{#From}\bruh-whatsapp.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#From}\Licencias.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; The one of an older version, which came inside, would be taken for the one of this.
Type: files; Name: "{app}\bruh-whatsapp.exe"

[Icons]
; The same name the program gives itself, so its window and its notices go with this icon.
Name: "{autoprograms}\Bruh Native"; Filename: "{app}\bruh-native.exe"; AppUserModelID: "pe.corx.BruhNative"
Name: "{autodesktop}\Bruh Native"; Filename: "{app}\bruh-native.exe"; AppUserModelID: "pe.corx.BruhNative"; Tasks: desktopicon

[Registry]
; «Abrir al iniciar» is turned on inside Bruh; without the program it would be left calling nobody. The conversations stay.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "BruhNative"; ValueType: none; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\bruh-native.exe"; Description: "{cm:LaunchProgram,Bruh Native}"; Flags: nowait postinstall skipifsilent
