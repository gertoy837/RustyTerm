#define MyAppName "RustyTerm"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Mochammad Mahardika (Kovara Studio)"
#define MyAppURL "https://github.com/gertoy837/RustyTerm"
#define MyAppExeName "rustyterm.exe"

[Setup]
; UUID unik untuk RustyTerm (jangan diubah di rilis berikutnya agar upgrade otomatis menimpa versi lama)
AppId={{8E9A7B2C-4D1F-4A6E-9B3C-2F5E8D1A7C40}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
; Installer tidak wajib minta hak admin jika diinstall untuk user sendiri
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=dist
OutputBaseFilename=RustyTerm-Setup-v{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Hapus baris di bawah jika kamu belum punya file icon .ico di folder assets
; SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent