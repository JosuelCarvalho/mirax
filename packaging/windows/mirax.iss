; Instalador do Mirax para Windows (Inno Setup 6), por usuário — sem
; pedir permissão de administrador.
;
; Normalmente chamado por packaging/windows/package.ps1:
;   iscc /DAppVersion=0.1.2 /DBinDir=...\target\release /DRepoDir=... /DOutputDir=...\dist mirax.iss
;
; Gera mirax-<versão>-x86_64-windows-setup.exe. Esse nome é um contrato com
; o atualizador do app (crates/mirax-infrastructure/src/update/assets.rs).
;
; O atualizador roda este instalador com
;   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /LOG=...
; e fecha o Mirax; no fim da instalação silenciosa o overlay é reaberto
; (seção [Run]). O atualizador reconhece uma instalação feita por aqui pelo
; desinstalador unins000.exe na pasta do programa.

#ifndef AppVersion
  #error "Defina a versão: iscc /DAppVersion=x.y.z"
#endif
#ifndef RepoDir
  #define RepoDir "..\.."
#endif
#ifndef BinDir
  #define BinDir RepoDir + "\target\release"
#endif
#ifndef OutputDir
  #define OutputDir RepoDir + "\dist"
#endif

; Assinatura (opcional): package.ps1 passa /DSigned=1 e /Smirax=<comando do
; signtool> quando há certificado (docs/WINDOWS-ASSINATURA.md). Sem isso o
; instalador sai sem assinatura, como sempre.

#define AppName "Mirax"
#define AppId "23CA09F7-B02D-42B0-BDAD-3781C3AE4A66"
#define AppUrl "https://github.com/JosuelCarvalho/mirax"
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
AppId={{{#AppId}}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=JosuelCarvalho
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Instalador do Mirax
; Por usuário: %LOCALAPPDATA%\Programs\Mirax, sem UAC.
PrivilegesRequired=lowest
DefaultDirName={userpf}\Mirax
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableWelcomePage=no
LicenseFile={#RepoDir}\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=mirax-{#AppVersion}-x86_64-windows-setup
SetupIconFile={#RepoDir}\assets\brand\mirax.ico
UninstallDisplayIcon={app}\mirax.exe
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ShowLanguageDialog=no
#ifdef Signed
SignTool=mirax
SignedUninstaller=yes
#endif
; Os processos do Mirax são encerrados em PrepareToInstall; o Gerenciador
; de Reinicialização fica de reserva para qualquer outro que segure arquivos.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "autostart"; Description: "Iniciar o Mirax com o Windows"; Flags: unchecked
Name: "desktopicon"; Description: "Criar um atalho na área de trabalho"; Flags: unchecked

[Files]
Source: "{#BinDir}\mirax.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\mirax-overlay.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoDir}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#RepoDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoDir}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\mirax.exe"; Comment: "Editor da mira do Mirax"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\mirax.exe"; Comment: "Editor da mira do Mirax"; Tasks: desktopicon

[Registry]
; Mesmo valor que o editor grava em "Iniciar com o Windows"
; (RegistryRunAutostart). Numa atualização silenciosa não é recriado, para
; respeitar quem desligou a opção no editor.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "Mirax"; ValueData: """{app}\mirax-overlay.exe"""; Tasks: autostart; Check: ShouldWriteAutostart

[Run]
; Instalação normal: oferece abrir o editor no fim (que inicia a mira).
Filename: "{app}\mirax.exe"; Description: "Abrir o Mirax"; Flags: nowait postinstall skipifsilent
; Atualização silenciosa (pelo próprio Mirax): reabre só a mira.
Filename: "{app}\mirax-overlay.exe"; Flags: nowait; Check: WizardSilent

[UninstallDelete]
; Arquivo de PID, registro de diagnóstico e downloads de atualização.
; A configuração (%APPDATA%\mirax: mira e presets) é mantida.
Type: filesandordirs; Name: "{localappdata}\mirax"

[Code]
var
  WasInstalled: Boolean;

function InitializeSetup(): Boolean;
begin
  // Chave de desinstalação criada pelo Inno: AppId entre chaves + "_is1".
  WasInstalled := RegKeyExists(HKCU,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + '{' + '{#AppId}' + '}_is1');
  Result := True;
end;

function ShouldWriteAutostart(): Boolean;
begin
  Result := (not WasInstalled) or (not WizardSilent);
end;

{ Encerra o Mirax que roda a partir de Dir: primeiro o pedido educado
  (mirax.exe stop apaga o arquivo de PID e o overlay sai sozinho), depois
  força o que ainda estiver aberto (inclusive o editor), só desta pasta. }
procedure StopMirax(const Dir: String);
var
  Code: Integer;
  Exe, Ps, Quoted: String;
begin
  Exe := AddBackslash(Dir) + 'mirax.exe';
  if FileExists(Exe) then
    Exec(Exe, 'stop', Dir, SW_HIDE, ewWaitUntilTerminated, Code);
  Ps := ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe');
  if FileExists(Ps) then
  begin
    Quoted := AddBackslash(Dir);
    StringChangeEx(Quoted, '''', '''''', True);
    Exec(Ps, '-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "' +
      'Get-Process -Name mirax,mirax-overlay -ErrorAction SilentlyContinue | ' +
      'Where-Object { $_.Path -like ''' + Quoted + '*'' } | Stop-Process -Force"',
      '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopMirax(ExpandConstant('{app}'));
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    StopMirax(ExpandConstant('{app}'));
    RegDeleteValue(HKCU, '{#RunKey}', 'Mirax');
  end;
end;
