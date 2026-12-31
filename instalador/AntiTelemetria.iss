; Instalador de AntiTelemetria (Inno Setup 6). Lo compila .github/workflows/compilar.yml:
;   ISCC.exe /DVersion=1.3.0 instalador\AntiTelemetria.iss
; Va a Archivos de programa, donde solo escribe un administrador: el programa funciona con esos permisos.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Origen
  #define Origen "..\salida\AntiTelemetria"
#endif
#ifndef Destino
  #define Destino "..\salida"
#endif

[Setup]
AppId={{C5B7A0E4-3C1D-4E0B-9A57-6E2B9F4D8A13}
AppName=AntiTelemetria
AppVersion={#Version}
AppVerName=AntiTelemetria {#Version}
AppPublisher=Bogdan Turcu
AppPublisherURL=https://github.com/bogdanturcu13/AntiTelemetria
AppSupportURL=https://github.com/bogdanturcu13/AntiTelemetria/issues
AppUpdatesURL=https://github.com/bogdanturcu13/AntiTelemetria/releases
VersionInfoVersion={#Version}
DefaultDirName={autopf}\AntiTelemetria
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#Destino}
OutputBaseFilename=AntiTelemetria-Instalador
SetupIconFile=..\recursos\icon.ico
UninstallDisplayIcon={app}\AntiTelemetria.exe
UninstallDisplayName=AntiTelemetria
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "escritorio"; Description: "Crear un acceso directo en el escritorio"
Name: "arranque"; Description: "Arrancar con Windows y vigilar en segundo plano"; Flags: unchecked

[Files]
Source: "{#Origen}\AntiTelemetria.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENCIAS.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AntiTelemetria"; Filename: "{app}\AntiTelemetria.exe"
Name: "{autodesktop}\AntiTelemetria"; Filename: "{app}\AntiTelemetria.exe"; Tasks: escritorio

[Run]
Filename: "{app}\AntiTelemetria.exe"; Parameters: "--arranque"; Flags: runhidden; Tasks: arranque
; La app pide administrador: sin runascurrentuser se abriría sin permisos y Windows daría el error 740.
Filename: "{app}\AntiTelemetria.exe"; Description: "Abrir AntiTelemetria"; Flags: nowait postinstall skipifsilent runascurrentuser

[Code]
// Cierra la copia que esté abierta, sea de donde sea: si no, al terminar se vería la versión antigua.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  R: Integer;
begin
  Result := '';
  ExtractTemporaryFile('AntiTelemetria.exe');
  Exec(ExpandConstant('{tmp}\AntiTelemetria.exe'), '--cerrar', '', SW_HIDE, ewWaitUntilTerminated, R);
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  R: Integer;
  Orden: String;
begin
  if Paso <> usUninstall then
    exit;
  Orden := '--desinstalar';
  if not UninstallSilent then
    if MsgBox('¿Quieres quitar también los bloqueos y dejar Windows como estaba?' + #13#10#13#10 +
      'Si eliges «No», seguirán activos y no tendrás el programa para quitarlos.', mbConfirmation, MB_YESNO) = IDNO then
      Orden := '--desinstalar-sin-deshacer';
  if (not Exec(ExpandConstant('{app}\AntiTelemetria.exe'), Orden, '', SW_HIDE, ewWaitUntilTerminated, R)) or (R <> 0) then
  begin
    if not UninstallSilent then
      MsgBox('No se han podido deshacer todos los cambios, así que el programa se queda instalado.' + #13#10#13#10 +
        'Ábrelo, usa Protección > Deshacer todos los cambios y vuelve a desinstalarlo.', mbError, MB_OK);
    Abort;
  end;
end;
