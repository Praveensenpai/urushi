#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef StageDir
  #error "StageDir must be provided via /DStageDir=..."
#endif
#ifndef OutputDir
  #define OutputDir "dist"
#endif
#ifndef IconFile
  #error "IconFile must be provided via /DIconFile=..."
#endif

[Setup]
AppId={{7E2D94D1-4B7C-4A9E-9B51-3E8A6C0F4D21}
AppName=Urushi
AppVersion={#AppVersion}
AppVerName=Urushi {#AppVersion}
AppPublisher=Praveensenpai
AppPublisherURL=https://github.com/Praveensenpai/urushi
AppSupportURL=https://github.com/Praveensenpai/urushi/issues
AppUpdatesURL=https://github.com/Praveensenpai/urushi/releases
DefaultDirName={autopf}\Urushi
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=urushi-windows-x86_64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\Urushi.exe
UninstallDisplayName=Urushi
LicenseFile={#StageDir}\Urushi-LICENSE.txt
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
ChangesEnvironment=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addtopath"; Description: "Add Urushi, ffmpeg, ffprobe, and mpv to PATH"; GroupDescription: "System integration:"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Urushi"; Filename: "{app}\Urushi.exe"; Comment: "Preview Anime4K upscaling and encode video"
Name: "{autodesktop}\Urushi"; Filename: "{app}\Urushi.exe"; Tasks: desktopicon; Comment: "Preview Anime4K upscaling and encode video"

[Run]
Filename: "{app}\Urushi.exe"; Description: "{cm:LaunchProgram,Urushi}"; Flags: nowait postinstall skipifsilent

[Code]
const
  UrushiRegKey = 'Software\Urushi';
  PathMarkerValue = 'PathAdded';

function GetEnvRoot: Integer;
begin
  if IsAdminInstallMode then
    Result := HKEY_LOCAL_MACHINE
  else
    Result := HKEY_CURRENT_USER;
end;

function GetEnvSubKey: string;
begin
  if IsAdminInstallMode then
    Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else
    Result := 'Environment';
end;

function NormalizeDir(const S: string): string;
var
  T: string;
begin
  T := Trim(S);
  if (Length(T) >= 2) and (T[1] = '"') and (T[Length(T)] = '"') then
    T := Copy(T, 2, Length(T) - 2);
  T := RemoveBackslashUnlessRoot(T);
  Result := Lowercase(T);
end;

function PathContainsDir(const PathValue, Dir: string): Boolean;
var
  Target, Remaining, Entry: string;
  SepPos: Integer;
begin
  Result := False;
  Target := NormalizeDir(Dir);
  Remaining := PathValue;
  while Remaining <> '' do
  begin
    SepPos := Pos(';', Remaining);
    if SepPos > 0 then
    begin
      Entry := Copy(Remaining, 1, SepPos - 1);
      Remaining := Copy(Remaining, SepPos + 1, Length(Remaining));
    end
    else
    begin
      Entry := Remaining;
      Remaining := '';
    end;
    if NormalizeDir(Entry) = Target then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

function RemoveDirFromPath(const PathValue, Dir: string): string;
var
  Target, Remaining, Entry, Built: string;
  SepPos: Integer;
begin
  Target := NormalizeDir(Dir);
  Remaining := PathValue;
  Built := '';
  while Remaining <> '' do
  begin
    SepPos := Pos(';', Remaining);
    if SepPos > 0 then
    begin
      Entry := Copy(Remaining, 1, SepPos - 1);
      Remaining := Copy(Remaining, SepPos + 1, Length(Remaining));
    end
    else
    begin
      Entry := Remaining;
      Remaining := '';
    end;
    if (Trim(Entry) <> '') and (NormalizeDir(Entry) <> Target) then
    begin
      if Built <> '' then
        Built := Built + ';' + Entry
      else
        Built := Entry;
    end;
  end;
  Result := Built;
end;

procedure AddInstallDirToPath(const Dir: string);
var
  Root: Integer;
  SubKey, CurrentPath, NewPath: string;
begin
  Root := GetEnvRoot;
  SubKey := GetEnvSubKey;
  if not RegQueryStringValue(Root, SubKey, 'Path', CurrentPath) then
    CurrentPath := '';
  if PathContainsDir(CurrentPath, Dir) then
    Exit;
  if (CurrentPath <> '') and (CurrentPath[Length(CurrentPath)] <> ';') then
    NewPath := CurrentPath + ';' + Dir
  else
    NewPath := CurrentPath + Dir;
  if RegWriteExpandStringValue(Root, SubKey, 'Path', NewPath) then
    RegWriteStringValue(Root, UrushiRegKey, PathMarkerValue, Dir);
end;

procedure RemoveInstallDirFromPath(const Dir: string);
var
  Root: Integer;
  SubKey, Marker, CurrentPath, NewPath: string;
begin
  Root := GetEnvRoot;
  if not RegQueryStringValue(Root, UrushiRegKey, PathMarkerValue, Marker) then
    Exit;
  if NormalizeDir(Marker) <> NormalizeDir(Dir) then
    Exit;
  SubKey := GetEnvSubKey;
  if RegQueryStringValue(Root, SubKey, 'Path', CurrentPath) then
  begin
    NewPath := RemoveDirFromPath(CurrentPath, Dir);
    if NewPath <> CurrentPath then
      RegWriteExpandStringValue(Root, SubKey, 'Path', NewPath);
  end;
  RegDeleteValue(Root, UrushiRegKey, PathMarkerValue);
  RegDeleteKeyIfEmpty(Root, UrushiRegKey);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddInstallDirToPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveInstallDirFromPath(ExpandConstant('{app}'));
end;
