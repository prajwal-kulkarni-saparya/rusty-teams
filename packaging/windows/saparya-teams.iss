#ifndef AppVersion
  #define AppVersion "0.11.12"
#endif

[Setup]
AppId={{8F3D4B2A-6C1E-4F9A-9D2B-7E5A1C3F8B0D}
AppName=Saparya Teams
AppVersion={#AppVersion}
AppVerName=Saparya Teams {#AppVersion}
AppPublisher=Saparya IT Solutions LLP
DefaultDirName={localappdata}\Programs\Saparya Teams
DefaultGroupName=Saparya Teams
AllowNoIcons=yes
PrivilegesRequired=lowest
SetupIconFile=..\..\crates\app\assets\icon\teams-fast.ico
UninstallDisplayIcon={app}\Saparya Teams.exe
OutputDir=..\..\dist\windows
OutputBaseFilename=Saparya-Teams-{#AppVersion}-windows-amd64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\teams.exe"; DestDir: "{app}"; DestName: "Saparya Teams.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Saparya Teams"; Filename: "{app}\Saparya Teams.exe"
Name: "{autodesktop}\Saparya Teams"; Filename: "{app}\Saparya Teams.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Saparya Teams.exe"; Description: "{cm:LaunchProgram,Saparya Teams}"; Flags: nowait postinstall skipifsilent
