#define AppVersion "0.10.3"
#ifndef PortableDir
  #define PortableDir "..\artifacts\v0.10.3\portable"
#endif
[Setup]
AppId={{4AC42608-FA04-47E6-989F-6CBE09FFE625}
AppName=LUMEN PDF
AppVersion={#AppVersion}
AppPublisher=LUMEN PDF contributors
DefaultDirName={localappdata}\Programs\LumenPDF
DisableProgramGroupPage=yes
UninstallDisplayName=LUMEN PDF
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\artifacts\v0.10.3
OutputBaseFilename=LumenPayload
#ifdef Smoke
Uninstallable=no
CreateUninstallRegKey=no
UsePreviousAppDir=no
UsePreviousTasks=no
#else
UsePreviousTasks=no
#endif
SetupIconFile=..\assets\lumen.ico
UninstallDisplayIcon={app}\LumenPDF.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
#ifndef Smoke
ChangesAssociations=yes
#endif
CloseApplications=no
RestartApplications=no
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "openwith"; Description: "Add LUMEN PDF to Open With (does not change your default)"; Flags: unchecked
Name: "defaultpdf"; Description: "Set LUMEN as the default PDF viewer and editor (confirm in Windows Settings)"; Flags: unchecked
[Files]
Source: "{#PortableDir}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: NeedsEngine
Source: "{#PortableDir}\*"; Excludes: "pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
#ifdef Smoke
  #define Programs "{app}\Start Menu"
  #define Desktop "{app}\Desktop"
#else
  #define Programs "{userprograms}"
  #define Desktop "{userdesktop}"
#endif
[InstallDelete]
; Only remove the shortcuts created by previous versions.
Type: files; Name: "{#Programs}\LUMEN PDF Rust\LUMEN PDF Eco.lnk"
Type: files; Name: "{#Programs}\LUMEN PDF Rust\LUMEN PDF Lite.lnk"
Type: files; Name: "{#Programs}\LUMEN PDF Rust\LUMEN PDF Rust.lnk"
Type: dirifempty; Name: "{#Programs}\LUMEN PDF Rust"
[Icons]
Name: "{#Programs}\LUMEN PDF"; Filename: "{app}\LumenPDF.exe"
Name: "{#Desktop}\LUMEN PDF"; Filename: "{app}\LumenPDF.exe"; Check: IncludeDesktop
#ifndef Smoke
[Registry]
; Per-user registration only. Windows owns the user's final .pdf association.
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "LUMEN PDF"; Flags: uninsdeletekey; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithList\LumenPDF.exe"; Flags: uninsdeletekey; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithProgids"; ValueType: string; ValueName: "LumenPDF.Rust.Document"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document"; ValueType: string; ValueData: "LUMEN PDF document"; Flags: uninsdeletekey; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\DefaultIcon"; ValueType: string; ValueData: """{app}\LumenPDF.exe"",0"; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\shell"; ValueType: string; ValueData: "open"; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\shell\open\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\shell\edit\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" --edit ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF.exe\shell\print\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" --print ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document\DefaultIcon"; ValueType: string; ValueData: """{app}\LumenPDF.exe"",0"; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document\shell"; ValueType: string; ValueData: "open"; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document\shell\open\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document\shell\edit\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" --edit ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\LumenPDF.Rust.Document\shell\print\command"; ValueType: string; ValueData: """{app}\LumenPDF.exe"" --print ""%1"""; Check: IncludePdf
Root: HKCU; Subkey: "Software\LumenPDF\Rust\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "LUMEN PDF"; Flags: uninsdeletekey; Check: IncludePdf
Root: HKCU; Subkey: "Software\LumenPDF\Rust\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "View, edit, annotate and print PDF documents with LUMEN."; Check: IncludePdf
Root: HKCU; Subkey: "Software\LumenPDF\Rust\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\LumenPDF.exe"",0"; Check: IncludePdf
Root: HKCU; Subkey: "Software\LumenPDF\Rust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pdf"; ValueData: "LumenPDF.Rust.Document"; Check: IncludePdf
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "LUMEN PDF"; ValueData: "Software\LumenPDF\Rust\Capabilities"; Flags: uninsdeletevalue; Check: IncludePdf
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "LUMEN PDF Rust"; Flags: deletevalue; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithList\LumenPDF-Rust.exe"; Flags: deletekey; Check: IncludePdf
Root: HKCU; Subkey: "Software\Classes\Applications\LumenPDF-Rust.exe"; Flags: deletekey; Check: IncludePdf
[Run]
; The custom wizard handles the silent payload's hand-off after file verification.
Filename: "ms-settings:defaultapps?registeredAppUser=LUMEN%20PDF"; Flags: shellexec nowait skipifsilent; Tasks: defaultpdf
Filename: "{app}\LumenPDF.exe"; Description: "Open LUMEN PDF"; Flags: nowait postinstall skipifsilent unchecked

#endif
[UninstallDelete]
Type: files; Name: "{app}\Lumen.mode"
[Code]
function NeedsEngine: Boolean;
var
  Engine: String;
begin
  Engine := ExpandConstant('{app}\pdfium.dll');
  Result := True;
  if FileExists(Engine) then
    Result := CompareText(GetSHA256OfFile(Engine), '{#GetSHA256OfFile(PortableDir + "\pdfium.dll")}') <> 0;
end;

function IncludeDesktop: Boolean;
begin
  Result := WizardIsTaskSelected('desktopicon') or
    FileExists(ExpandConstant('{#Desktop}\LUMEN PDF Rust.lnk'));
end;

#ifndef Smoke
function IncludePdf: Boolean;
begin
  { Keep the same document ProgID and refresh previously installed commands. }
  Result := WizardIsTaskSelected('openwith') or WizardIsTaskSelected('defaultpdf') or
    RegKeyExists(HKCU, 'Software\Classes\LumenPDF.Rust.Document') or
    RegKeyExists(HKCU, 'Software\Classes\Applications\LumenPDF-Rust.exe');
end;
#endif

procedure CurStepChanged(Step: TSetupStep);
var
  Mode: String;
begin
  if Step = ssPostInstall then begin
    if FileExists(ExpandConstant('{#Desktop}\LUMEN PDF.lnk')) then
      DeleteFile(ExpandConstant('{#Desktop}\LUMEN PDF Rust.lnk'));
    if FileExists(ExpandConstant('{app}\LumenPDF.exe')) then
      DeleteFile(ExpandConstant('{app}\LumenPDF-Rust.exe'));
#ifdef Smoke
    if WizardIsTaskSelected('defaultpdf') then
      SaveStringToFile(ExpandConstant('{app}\requested-default.txt'), 'pdf', False);
#endif
    if (ExpandConstant('{param:LUMENMODE|}') = 'Keep') and
       FileExists(ExpandConstant('{app}\Lumen.mode')) then exit;
    Mode := ExpandConstant('{param:LUMENMODE|Auto}');
    if (Mode <> 'Full') and (Mode <> 'Lite') and (Mode <> 'Eco') then
      Mode := 'Auto';
    Mode := Mode + '|' + GetDateTimeString('yyyymmddhhnnsszzz', '-', ':') + '-' + IntToStr(Random(1000000));
    if not SaveStringToFile(ExpandConstant('{app}\Lumen.mode'), Mode, False) then
      RaiseException('Setup could not save the starting mode.');
  end;
end;
