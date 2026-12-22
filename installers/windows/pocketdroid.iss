; SPDX-License-Identifier: GPL-3.0-or-later
; Inno Setup script for the unsigned Windows installer (D-021).
; Build the app folder first with: installers\windows\build-bundle.ps1 (includes pocketdroid-link.apk)
; Then compile with Inno Setup 6: ISCC.exe installers\windows\pocketdroid.iss
; Output: dist\windows\Pocketdroid-Setup.exe

#define MyAppName "Pocketdroid"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "GoboVR"
#define MyAppURL "https://github.com/GoboVR/pocketdroid"
#define MyAppExeName "pocketdroid_gui.exe"

[Setup]
AppId={{6f8a3f79-5e5c-4d7b-9a1e-2f7c1c3b9d10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={localappdata}\Programs\Pocketdroid
DefaultGroupName=Pocketdroid
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist\windows
OutputBaseFilename=Pocketdroid-Setup
SetupIconFile=..\..\gui\windows\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startmenu"; Description: "Add a Start Menu shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked
Name: "qemu"; Description: "Install QEMU and the UEFI firmware now (needed before Android can start; asks for admin)"; GroupDescription: "Virtual machine:"; Flags: checkedonce
Name: "launch"; Description: "Start Pocketdroid now"; GroupDescription: "After install:"; Flags: checkedonce

[Files]
Source: "..\..\dist\windows\app\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Pocketdroid"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: startmenu

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Check: NeedsAddPath('{app}')

[Run]
Filename: "{app}\pocketdroid.exe"; Parameters: "install-qemu"; StatusMsg: "Installing QEMU and the UEFI firmware..."; Flags: waituntilterminated; Tasks: qemu; Check: QemuMissing
Filename: "{app}\{#MyAppExeName}"; Description: "Start Pocketdroid"; Flags: nowait postinstall skipifsilent; Tasks: launch

[Code]
function NeedsAddPath(Param: string): Boolean;
var
  OrigPath: string;
begin
  Result := True;
  if RegQueryStringValue(HKCU, 'Environment', 'Path', OrigPath) then
    Result := Pos(';' + Uppercase(Param) + ';', ';' + Uppercase(OrigPath) + ';') = 0;
end;

function QemuMissing: Boolean;
begin
  Result := not FileExists(ExpandConstant('{commonpf}\qemu\qemu-system-x86_64.exe')) and
            not FileExists(ExpandConstant('{commonpf32}\qemu\qemu-system-x86_64.exe'));
end;

function RemovePathEntry(Orig, Dir: string): string;
var
  Rest, Part: string;
begin
  Result := '';
  Rest := Orig;
  while Rest <> '' do
  begin
    if Pos(';', Rest) > 0 then
    begin
      Part := Copy(Rest, 1, Pos(';', Rest) - 1);
      Rest := Copy(Rest, Pos(';', Rest) + 1, Length(Rest));
    end
    else
    begin
      Part := Rest;
      Rest := '';
    end;
    if (Part <> '') and (Uppercase(Part) <> Uppercase(Dir)) then
    begin
      if Result <> '' then Result := Result + ';';
      Result := Result + Part;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  OrigPath: string;
  Found: Boolean;
  AppDir: string;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    AppDir := ExpandConstant('{app}');
    Found := RegQueryStringValue(HKCU, 'Environment', 'Path', OrigPath);
    if Found then
      RegWriteExpandStringValue(HKCU, 'Environment', 'Path', RemovePathEntry(OrigPath, AppDir));
  end;
end;
