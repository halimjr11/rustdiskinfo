[Setup]
AppId=halimjr11.RustDiskInfo
AppName=RustDiskInfo
AppVersion={#AppVersion}
AppPublisher=halimjr11
AppPublisherURL=https://github.com/halimjr11/rustdiskinfo
DefaultDirName={localappdata}\Programs\RustDiskInfo
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=RustDiskInfo-Setup-x64
UninstallDisplayIcon={app}\RustDiskInfo.exe
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\target\release\RustDiskInfo.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\RustDiskInfo"; Filename: "{app}\RustDiskInfo.exe"
Name: "{userdesktop}\RustDiskInfo"; Filename: "{app}\RustDiskInfo.exe"
