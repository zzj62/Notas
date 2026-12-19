[Setup]
AppId={{BA4E1082-9472-4A4D-9824-3C270AAA165F}
AppName=Notas
AppVersion=0.1.1
AppVerName=Notas 0.1.1
VersionInfoVersion=0.1.1.0
DefaultDirName={localappdata}\Programs\NotasRust
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
SetupIconFile=..\nativa\notas.ico
UninstallDisplayIcon={app}\Notas.exe
WizardStyle=modern
ShowLanguageDialog=no
OutputDir=..\dist
OutputBaseFilename=Notas-Setup-0.1.1-x64
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"
[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"
[Files]
Source: "..\dist\Notas.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\Notas.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Notas"; Filename: "{app}\Notas.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Notas"; Filename: "{app}\Notas.exe"; WorkingDir: "{app}"; Tasks: desktop
Name: "{userappdata}\Microsoft\Windows\SendTo\Notas"; Filename: "{app}\Notas.exe"; WorkingDir: "{app}"
[Registry]
#define ExeName "{app}\Notas.exe"
#define Cap "Software\NotasRust\Capabilities"
#define AppKey "Software\Classes\Applications\Notas.exe"
#define Prog "Software\Classes\NotasRust.Document"
#define Verb "Software\Classes\*\shell\NotasRust"
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\Notas.exe"; ValueType: string; ValueData: "{#ExeName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#AppKey}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Notas"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Prog}"; ValueType: string; ValueData: "Documento de texto de Notas"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Verb}"; ValueType: string; ValueData: "Abrir con Notas"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Verb}"; ValueType: string; ValueName: "Icon"; ValueData: """{#ExeName}"",0"
Root: HKCU; Subkey: "{#Verb}\command"; ValueType: string; ValueData: """{#ExeName}"" ""%1"""
Root: HKCU; Subkey: "{#Verb}"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Document"
Root: HKCU; Subkey: "{#Prog}\shell\open"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Document"
Root: HKCU; Subkey: "{#Prog}\DefaultIcon"; ValueType: string; ValueData: """{#ExeName}"",0"
Root: HKCU; Subkey: "{#Prog}\shell\open\command"; ValueType: string; ValueData: """{#ExeName}"" ""%1"""
Root: HKCU; Subkey: "{#AppKey}\DefaultIcon"; ValueType: string; ValueData: """{#ExeName}"",0"
Root: HKCU; Subkey: "{#AppKey}\shell\open\command"; ValueType: string; ValueData: """{#ExeName}"" ""%1"""
Root: HKCU; Subkey: "{#Cap}"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Notas"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Cap}"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Editor de texto y biblioteca de notas locales"
Root: HKCU; Subkey: "{#Cap}"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{#ExeName}"",0"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "NotasRust"; ValueData: "{#Cap}"; Flags: uninsdeletevalue
#include "types.iss"
[Run]
Filename: "{app}\Notas.exe"; Description: "{cm:LaunchProgram,Notas}"; Flags: nowait postinstall skipifsilent

[Code]
// Switch the GUI thread before Inno creates the wizard and its controls.
// The system DPI mode remains the fallback on early Windows 10 builds.
function SetThreadDpiAwarenessContext(Context: LongInt): LongInt;
  external 'SetThreadDpiAwarenessContext@user32.dll stdcall delayload';

procedure ConfigureDpi;
begin
  if GetWindowsVersion >= $0A000000 then
    try
      if SetThreadDpiAwarenessContext(-4) = 0 then
        SetThreadDpiAwarenessContext(-3);
    except
      Log('Using system DPI scaling');
    end;
end;

function InitializeSetup(): Boolean;
begin
  ConfigureDpi;
  Result := True;
end;

function InitializeUninstall(): Boolean;
begin
  ConfigureDpi;
  Result := True;
end;
