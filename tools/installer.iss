#ifndef AppVersion
  #error AppVersion is required.
#endif
#ifndef PayloadDir
  #error PayloadDir must point to the unpacked Windows distribution.
#endif
#define ProductName "MD Converters Desktop"
#define AppExe "md-converters-rust.exe"
#if !FileExists(PayloadDir + "\" + AppExe)
  #error The Windows executable is missing from PayloadDir.
#endif

; Only the CI build substitutes a disposable Windows profile and application ID.
#ifdef InstallerTestRoot
  #define ProductId "MDConvertersDesktop.Test." + ExtractFileName(InstallerTestRoot)
  #define ProgramsDir InstallerTestRoot + "\Programs"
  #define DesktopDir InstallerTestRoot + "\Desktop"
  #define UserDir InstallerTestRoot + "\LocalAppData"
#else
  #define ProductId "Pikov.MDConvertersDesktop"
  #define ProgramsDir "{userprograms}"
  #define DesktopDir "{userdesktop}"
  #define UserDir "{localappdata}"
#endif
#define InstallDir UserDir + "\Programs\" + ProductName
#define PascalPath(str Value) StringChange(Value, "'", "''")

[Setup]
AppId={#ProductId}
AppName={#ProductName}
AppVersion={#AppVersion}
AppPublisher=Vitaly Pikov
AppPublisherURL=https://github.com/pikov-vitaliy/md-converters-rust
AppSupportURL=https://github.com/pikov-vitaliy/md-converters-rust/issues
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#ProductName}
VersionInfoDescription={#ProductName} Setup
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={#InstallDir}
UsePreviousAppDir=no
DisableDirPage=yes
AlwaysShowDirOnReadyPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
ShowLanguageDialog=yes
LanguageDetectionMethod=none
UsePreviousLanguage=yes
UsePreviousTasks=yes
CloseApplications=no
RestartApplications=no
SetupIconFile=..\assets\listok.ico
UninstallDisplayIcon={app}\{#AppExe}
WizardStyle=modern dynamic windows11
WizardImageFile=..\assets\icon-source.png
WizardImageFileDynamicDark=..\assets\icon-source.png
WizardSmallImageFile=..\assets\icon-source.png
WizardSmallImageFileDynamicDark=..\assets\icon-source.png
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=md-converters-rust-{#AppVersion}-setup-x64
#ifdef SignBuild
  #if SignBuild != "1"
    #error Use SignBuild=1 to sign Setup and Uninstall, or omit it.
  #endif
SignTool=mdsign
SignedUninstaller=yes
#else
SignedUninstaller=no
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
english.WelcomeLabel1=Install [name]
english.WelcomeLabel2=Convert documents to Markdown on your PC, even offline.%n%nSetup will install [name/ver] for your Windows account. You can choose where to add shortcuts on the next page.%n%nThe app requires Microsoft Edge WebView2 Runtime.
english.WizardSelectTasks=Shortcuts
english.SelectTasksDesc=Where would you like shortcuts for [name]?
english.SelectTasksLabel2=Choose one, both or neither. If the name is already in use, Setup will add a number to the new shortcut.
english.ReadyMemoTasks=Shortcuts:
english.FinishedHeadingLabel=[name] is ready
english.FinishedLabel=You can change your shortcuts by running Setup again.
russian.WelcomeLabel1=Установка [name]
russian.WelcomeLabel2=Программа преобразует документы в Markdown на вашем компьютере даже без интернета.%n%n[name/ver] будет доступна в вашей учётной записи Windows. На следующем шаге можно выбрать, где создать ярлыки.%n%nДля работы нужен Microsoft Edge WebView2 Runtime.
russian.WizardSelectTasks=Ярлыки
russian.SelectTasksDesc=Где создать ярлыки для [name]?
russian.SelectTasksLabel2=Можно выбрать одно место, оба или ни одного. Если ярлык с таким именем уже есть, к имени нового добавится номер.
russian.ReadyMemoTasks=Ярлыки:
russian.FinishedHeadingLabel=Установка [name] завершена
russian.FinishedLabel=Чтобы изменить набор ярлыков, снова запустите установщик.

[CustomMessages]
english.StartShortcut=Add a shortcut to the &Start menu
english.DesktopShortcut=Add a shortcut to the &desktop
english.Launch=Open %1
english.ShortcutError=Setup could not update a shortcut in %1. You can run Setup again to retry.
english.InstallConflict=This folder already contains files. Move them to another folder and run Setup again.%n%n%1
english.UnsafeFolder=The installation path has changed or contains a folder link. Restore the original folders and try again.%n%n%1
russian.StartShortcut=Создать ярлык в меню «&Пуск»
russian.DesktopShortcut=Создать ярлык на &рабочем столе
russian.Launch=Запустить %1
russian.ShortcutError=Не удалось обновить ярлык в папке %1. Чтобы повторить попытку, снова запустите установщик.
russian.InstallConflict=В этой папке уже есть файлы. Перенесите их в другую папку и повторите установку.%n%n%1
russian.UnsafeFolder=Путь установки изменился или содержит ссылку на другую папку. Восстановите исходные папки и повторите попытку.%n%n%1

[Tasks]
Name: "startmenu"; Description: "{cm:StartShortcut}"
Name: "desktopicon"; Description: "{cm:DesktopShortcut}"; Flags: unchecked

[Files]
; Keep these destinations in sync with SafeInstallPath.
Source: "{#PayloadDir}\*"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "{#PayloadDir}\licenses\sources\*"; DestDir: "{app}\licenses\sources"; Flags: ignoreversion

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:Launch,{#ProductName}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  ShortcutKey = 'Software\{#ProductId}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#ProductId}_is1';
  MaxNames = 99;

procedure FitLogo(Image: TBitmapImage);
begin
  Image.SetBounds(Image.Left + ScaleX(12), (Image.Height - Image.Width) div 2,
    Image.Width - ScaleX(24), Image.Width - ScaleX(24));
end;

procedure InitializeWizard;
begin
  FitLogo(WizardForm.WizardBitmapImage);
  FitLogo(WizardForm.WizardBitmapImage2);
end;

function IsReparsePoint(const Path: String): Boolean;
var
  Item: TFindRec;
begin
  Result := False;
  if FindFirst(Path, Item) then begin
    FindClose(Item);
    Result := Item.Attributes and FILE_ATTRIBUTE_REPARSE_POINT <> 0;
  end;
end;

function SafeInstallPath: Boolean;
var
  Folder: String;
begin
  Folder := ExpandConstant('{app}');
  Result := PathSame(Folder, ExpandConstant('{#PascalPath(InstallDir)}'))
    and not IsReparsePoint(ExtractFileDir(Folder))
    and not IsReparsePoint(Folder)
    and not IsReparsePoint(Folder + '\licenses')
    and not IsReparsePoint(Folder + '\licenses\sources');
  if not Result then Log('Refused a changed or redirected installation path.');
end;

function InitializeUninstall: Boolean;
begin
  Result := SafeInstallPath;
  if not Result then
    SuppressibleMsgBox(FmtMessage(CustomMessage('UnsafeFolder'), [ExpandConstant('{app}')]),
      mbError, MB_OK, IDOK);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Folder: String;
  Item: TFindRec;
begin
  Folder := ExpandConstant('{app}');
  Result := FmtMessage(CustomMessage('UnsafeFolder'), [Folder]);
  if not SafeInstallPath then exit;
  Result := FmtMessage(CustomMessage('InstallConflict'), [Folder]);
  if not RegKeyExists(HKCU, UninstallKey) and FindFirst(Folder + '\*', Item) then
    try
      repeat
        if (Item.Name <> '.') and (Item.Name <> '..') then exit;
      until not FindNext(Item);
    finally
      FindClose(Item);
    end;
  Result := '';
end;

function ShortcutName(const Folder: String; Number: Integer): String;
begin
  Result := AddBackslash(Folder) + '{#ProductName}';
  if Number > 1 then Result := Result + ' (' + IntToStr(Number) + ')';
  Result := Result + '.lnk';
end;

function MatchesShortcut(const Path, Digest: String): Boolean;
var
  Item: TFindRec;
begin
  Result := False;
  if not FindFirst(Path, Item) then exit;
  FindClose(Item);
  if Item.Attributes and (FILE_ATTRIBUTE_DIRECTORY or FILE_ATTRIBUTE_REPARSE_POINT) <> 0 then exit;
  Result := GetSHA256OfFile(Path) = Digest;
end;

// [Icons] would unconditionally delete the path even after someone replaced the link.
// Remember only a number and digest. Never take a deletion path from the registry.
function SyncShortcut(const Folder, Key: String; Wanted: Boolean): Boolean;
var
  State, Path, TempLink, Digest: String;
  Number: Integer;
begin
  Result := False;
  if RegQueryStringValue(HKCU, ShortcutKey, Key, State) then begin
    Number := StrToIntDef(Copy(State, 1, Pos(':', State) - 1), 0);
    if (Number >= 1) and (Number <= MaxNames) then begin
      Path := ShortcutName(Folder, Number);
      Digest := Copy(State, Pos(':', State) + 1, MaxInt);
      if MatchesShortcut(Path, Digest) then begin
        if Wanted then begin
          Result := True;
          exit;
        end;
        if not DeleteFile(Path) then exit;
      end;
    end;
    if not RegDeleteValue(HKCU, ShortcutKey, Key) then exit;
  end;
  if not Wanted then begin
    Result := True;
    exit;
  end;

  TempLink := CreateShellLink(ExpandConstant('{tmp}\') + Key + '.lnk',
    '{#ProductName}', ExpandConstant('{app}\{#AppExe}'), '',
    ExpandConstant('{app}'), '', 0, SW_SHOWNORMAL);
  Digest := GetSHA256OfFile(TempLink);
  for Number := 1 to MaxNames do begin
    Path := ShortcutName(Folder, Number);
    if CopyFile(TempLink, Path, True) then begin
      Result := RegWriteStringValue(HKCU, ShortcutKey, Key, IntToStr(Number) + ':' + Digest);
      if not Result and MatchesShortcut(Path, Digest) then DeleteFile(Path);
      exit;
    end;
    if not FileExists(Path) and not DirExists(Path) then exit;
  end;
end;

procedure UpdateShortcut(const Folder, Key: String; Wanted: Boolean);
var
  Updated: Boolean;
begin
  try
    Updated := SyncShortcut(Folder, Key, Wanted);
  except
    Updated := False;
    Log(GetExceptionMessage);
  end;
  if not Updated then begin
    Log('Could not update shortcut: ' + Key);
    SuppressibleMsgBox(FmtMessage(CustomMessage('ShortcutError'), [Folder]),
      mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then begin
    UpdateShortcut(ExpandConstant('{#PascalPath(ProgramsDir)}'), 'StartMenu', WizardIsTaskSelected('startmenu'));
    UpdateShortcut(ExpandConstant('{#PascalPath(DesktopDir)}'), 'Desktop', WizardIsTaskSelected('desktopicon'));
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then begin
    UpdateShortcut(ExpandConstant('{#PascalPath(ProgramsDir)}'), 'StartMenu', False);
    UpdateShortcut(ExpandConstant('{#PascalPath(DesktopDir)}'), 'Desktop', False);
    RegDeleteKeyIfEmpty(HKCU, ShortcutKey);
  end;
end;
