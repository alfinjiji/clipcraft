; Makes the Windows installer from app/build/windows/x64/runner/Release.
; Usage, on Windows: iscc /DVersion=1.2.3 packaging\windows.iss
[Setup]
AppId={{6C1C2C0E-2D3B-4B0B-9C55-3C0C6D9E7A41}
AppName=ClipCraft
AppVersion={#Version}
AppPublisher=ClipCraft
AppPublisherURL=https://github.com/alfinjiji/clipcraft
DefaultDirName={autopf}\ClipCraft
DisableProgramGroupPage=yes
; For the current user, so that no administrator is needed.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
SetupIconFile=..\app\windows\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\clipcraft.exe
OutputDir=..\dist
OutputBaseFilename=clipcraft_{#Version}_windows_setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\app\build\windows\x64\runner\Release\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[InstallDelete]
Type: filesandordirs; Name: "{app}\data"

[Icons]
Name: "{autoprograms}\ClipCraft"; Filename: "{app}\clipcraft.exe"
Name: "{autodesktop}\ClipCraft"; Filename: "{app}\clipcraft.exe"; Tasks: desktop

[Tasks]
Name: desktop; Description: "Put an icon on the desktop"; Flags: unchecked

[Run]
Filename: "{app}\clipcraft.exe"; Description: "Start ClipCraft"; Flags: nowait postinstall skipifsilent
; When the app updated itself, it starts again.
Filename: "{app}\clipcraft.exe"; Flags: nowait; Check: Updated

[Code]
function Updated: Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;
