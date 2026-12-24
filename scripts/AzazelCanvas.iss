; Compile with ISCC /DReleaseDir=<absolute delivery folder> AzazelCanvas.iss
#define Binary ReleaseDir + "\AzazelCanvas.exe"
#define Version GetStringFileInfo(Binary, "ProductVersion")
#define Digest UpperCase(GetSHA256OfFile(Binary))
#define Previous "DE666278E382DC38BDB4FCD100CD213B754B8F37BA1DB888F9BF3C15B5F2A8F8"
#if Version != "1.0.0-rc.14"
  #error Unexpected desktop release
#endif

[Setup]
AppId=AzazelCanvas.Lacre
AppName=Azazel Canvas
AppVersion={#Version}
AppVerName=Azazel Canvas {#Version}
VersionInfoVersion=1.0.0.14
VersionInfoProductVersion=1.0.0.14
VersionInfoProductTextVersion={#Version}
DefaultDirName={localappdata}\Programs\AzazelCanvas
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\AzazelCanvas.ico
UninstallDisplayIcon={app}\AzazelCanvas.exe
UninstallDisplayName=Azazel Canvas
WizardStyle=modern
OutputDir={#ReleaseDir}
OutputBaseFilename=AzazelCanvas-{#Version}-x64-Setup
Compression=lzma/fast
SolidCompression=yes
CloseApplications=no
RestartApplications=no
SetupMutex=AzazelCanvas.Lacre.Maintenance
AllowCancelDuringInstall=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.Mode=Choose a version
es.Mode=Elige una versión
en.Detail=Close Canvas before continuing. Setup checks the executable and its receipt. Your collections and preferences stay in place.
es.Detail=Cierra Canvas antes de continuar. El instalador verifica el ejecutable y su recibo. Tus colecciones y preferencias se conservan.
en.Current=Install, update or repair {#Version}
es.Current=Instalar, actualizar o reparar {#Version}
en.Previous=Restore the verified Lacre 1.0.0-rc.12 backup
es.Previous=Restaurar el respaldo verificado de Lacre 1.0.0-rc.12
en.Unsafe=Unexpected file, receipt or redirected location. Check the installation before continuing:
es.Unsafe=Archivo, recibo o ruta redirigida inesperados. Revisa la instalación antes de continuar:
en.Failed=Cannot replace or verify the files. Close Canvas and retry. Keep this backup:
es.Failed=No se pudieron sustituir o verificar los archivos. Cierra Canvas y reintenta. Conserva este respaldo:
en.Runtime=Install the Microsoft Visual C++ x64 runtime before installing Canvas.
es.Runtime=Instala el entorno de ejecución Microsoft Visual C++ x64 antes de instalar Canvas.
en.Busy=Close Canvas and any other program using this file, then retry:
es.Busy=Cierra Canvas y cualquier programa que esté usando este archivo y vuelve a intentarlo:
en.Recovery=The previous version could not be restored. Do not open Canvas. Run setup again and check:
es.Recovery=No se pudo restaurar la versión anterior. No abras Canvas. Vuelve a ejecutar el instalador y revisa:

[Files]
Source: "{#Binary}"; DestDir: "{tmp}"; Flags: deleteafterinstall; AfterInstall: Activate

[Icons]
Name: "{userprograms}\Azazel Canvas"; Filename: "{app}\AzazelCanvas.exe"; WorkingDir: "{app}"; Check: NewShortcut

[Code]
const
  Current = '{#Digest}';
  Previous = '{#Previous}';
  InvalidAttributes = $FFFFFFFF;
var
  Mode: TInputOptionWizardPage;
  Original, Target, Backup, Exe, Receipt: String;
  Changed, Completed: Boolean;

function Attributes(Path: String): LongWord;
  external 'GetFileAttributesW@kernel32.dll stdcall';
function MoveReplace(Source, Dest: String; Flags: LongWord): Boolean;
  external 'MoveFileExW@kernel32.dll stdcall';
function OpenExclusive(Path: String; Access, Share, Security, Disposition, Flags, Template: LongWord): Integer;
  external 'CreateFileW@kernel32.dll stdcall';
function CloseNative(Handle: Integer): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';
function CreateTemp(Directory, Prefix: String; Unique: LongWord; Buffer: String): LongWord;
  external 'GetTempFileNameW@kernel32.dll stdcall';

procedure Require(Ok: Boolean; Path: String);
begin
  if not Ok then RaiseException(CustomMessage('Unsafe') + #13#10 + Path);
end;

procedure Plain(Path: String);
var A: LongWord; Parent: String;
begin
  while Length(Path) > 3 do begin
    A := Attributes(Path);
    if A = InvalidAttributes then
      Require((DLLGetLastError = 2) or (DLLGetLastError = 3), Path)
    else
      Require((A and $400) = 0, Path);
    Parent := ExtractFileDir(Path);
    if Parent = Path then Break;
    Path := Parent;
  end;
end;

procedure Paths;
begin
  Exe := ExpandConstant('{app}\AzazelCanvas.exe');
  Receipt := ExpandConstant('{app}\installed.sha256');
  Require(CompareText(ExpandConstant('{app}'), ExpandConstant('{localappdata}\Programs\AzazelCanvas')) = 0, Exe);
  Plain(Exe);
  Plain(Receipt);
end;

procedure RequireClosed(Path: String);
var Handle: Integer;
begin
  if not FileExists(Path) then Exit;
  Handle := OpenExclusive(Path, $80010000, 0, 0, 3, $00200000, 0);
  if Handle = -1 then RaiseException(CustomMessage('Busy') + #13#10 + Path);
  CloseNative(Handle);
end;

function Hash(Path: String): String;
begin
  Plain(Path);
  Result := Uppercase(GetSHA256OfFile(Path));
end;

function ReadReceipt(Path: String): String;
var S: AnsiString;
begin
  Plain(Path);
  Require(LoadStringFromFile(Path, S), Path);
  Result := Uppercase(Trim(String(S)));
  Require((Result = Previous) or (Result = Current), Path);
end;

function Archive(Digest: String): String;
begin
  Result := ExpandConstant('{localappdata}\AzazelCanvas-Backups\Lacre-') + Digest;
end;

procedure VerifyPair(Dir, Digest: String);
begin
  Require(Hash(Dir + '\AzazelCanvas.exe') = Digest, Dir);
  Require(ReadReceipt(Dir + '\installed.sha256') = Digest, Dir);
end;

procedure Preserve(Digest: String);
var Dir, FileName, Proof: String;
begin
  Dir := Archive(Digest);
  Plain(Dir);
  Require(ForceDirectories(Dir), Dir);
  FileName := Dir + '\AzazelCanvas.exe';
  Proof := Dir + '\installed.sha256';
  Plain(FileName);
  Plain(Proof);
  if not FileExists(FileName) then Require(FileCopy(Exe, FileName, True), FileName);
  Require(Hash(FileName) = Digest, FileName);
  if not FileExists(Proof) then Require(SaveStringToFile(Proof, AnsiString(Digest), False), Proof);
  VerifyPair(Dir, Digest);
end;

function NewShortcut: Boolean;
begin
  Result := not FileExists(ExpandConstant('{userprograms}\Azazel Canvas.lnk'));
end;

procedure InitializeWizard;
begin
  Mode := CreateInputOptionPage(wpWelcome, CustomMessage('Mode'), 'Azazel Canvas',
    CustomMessage('Detail'), True, False);
  Mode.Add(CustomMessage('Current'));
  if FileExists(Archive(Previous) + '\AzazelCanvas.exe') then
    Mode.Add(CustomMessage('Previous'));
  Mode.SelectedValueIndex := 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var Proof: String;
begin
  Result := '';
  try
    Paths;
    RequireClosed(Exe);
    RequireClosed(Receipt);
    if not FileExists(ExpandConstant('{sys}\vcruntime140.dll')) then begin
      Result := CustomMessage('Runtime');
      Exit;
    end;
    Target := Current;
    if Mode.SelectedValueIndex = 1 then begin
      Target := Previous;
      VerifyPair(Archive(Previous), Previous);
    end;
    Original := '';
    Proof := '';
    if FileExists(Receipt) then Proof := ReadReceipt(Receipt);
    if FileExists(Exe) then begin
      Original := Hash(Exe);
      Require((Original = Current) or (Original = Previous), Exe);
      { Interrupted replacement: only reconcile two known builds with a verified backup. }
      if Proof <> Original then begin
        if Proof <> '' then VerifyPair(Archive(Proof), Proof)
        else Require(Original = Current, Exe);
      end;
      Preserve(Original);
    end else if Proof <> '' then
      VerifyPair(Archive(Proof), Proof);
    if Original <> '' then Backup := Archive(Original) else Backup := ExpandConstant('{app}');
  except
    Result := GetExceptionMessage;
  end;
end;

function StageName: String;
var Dir, Buffer: String;
begin
  Dir := ExpandConstant('{app}');
  Require(Length(Dir) < 246, Dir);
  SetLength(Buffer, 260);
  Require(CreateTemp(Dir, 'azc', 0, Buffer) <> 0, Dir);
  Result := Copy(Buffer, 1, Pos(#0, Buffer) - 1);
  Require(CompareText(ExtractFileDir(Result), Dir) = 0, Dir);
end;

procedure ReplacePair(Source, Digest, Expected: String);
var Staged, Proof: String;
begin
  Paths;
  Staged := StageName;
  Proof := '';
  try
    Proof := StageName;
    Require(FileCopy(Source, Staged, False), Staged);
    Require(Hash(Staged) = Digest, Staged);
    Require(SaveStringToFile(Proof, AnsiString(Digest), False), Proof);
    Require(ReadReceipt(Proof) = Digest, Proof);
    if Expected = '' then Require(not FileExists(Exe), Exe)
    else Require(Hash(Exe) = Expected, Exe);
    if not MoveReplace(Staged, Exe, 9) then RaiseException(CustomMessage('Failed') + Backup);
    Changed := True;
    if not MoveReplace(Proof, Receipt, 9) then RaiseException(CustomMessage('Failed') + Backup);
    VerifyPair(ExpandConstant('{app}'), Digest);
  finally
    if FileExists(Staged) then DeleteFile(Staged);
    if (Proof <> '') and FileExists(Proof) then DeleteFile(Proof);
  end;
end;

procedure Activate;
var Source: String;
begin
  Source := ExpandConstant('{tmp}\AzazelCanvas.exe');
  Require(Hash(Source) = Current, Source);
  if Target = Previous then Source := Archive(Previous) + '\AzazelCanvas.exe';
  ReplacePair(Source, Target, Original);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if (Step = ssPostInstall) and (Target = Previous) then begin
    Require(RegWriteStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\AzazelCanvas.Lacre_is1',
      'DisplayVersion', '1.0.0-rc.12'), Exe);
  end;
  if Step = ssDone then Completed := True;
end;

procedure DeinitializeSetup;
begin
  if Changed and not Completed then begin
    try
      Paths;
      if Original <> '' then begin
        VerifyPair(Backup, Original);
        ReplacePair(Backup + '\AzazelCanvas.exe', Original, Target);
      end else begin
        Require(Hash(Exe) = Target, Exe);
        Require(DeleteFile(Exe), Exe);
        if FileExists(Receipt) and (ReadReceipt(Receipt) = Target) then Require(DeleteFile(Receipt), Receipt);
      end;
    except
      MsgBox(CustomMessage('Recovery') + #13#10 + Backup + #13#10 + GetExceptionMessage, mbError, MB_OK);
    end;
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := False;
  try
    Paths;
    RequireClosed(Exe);
    RequireClosed(Receipt);
    VerifyPair(ExpandConstant('{app}'), ReadReceipt(Receipt));
    Result := True;
  except
    MsgBox(GetExceptionMessage, mbError, MB_OK);
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
    Paths;
    VerifyPair(ExpandConstant('{app}'), ReadReceipt(Receipt));
    Require(DeleteFile(Exe), Exe);
    Require(DeleteFile(Receipt), Receipt);
  end;
end;
