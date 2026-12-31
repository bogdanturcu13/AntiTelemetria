; Instalador de Chivato (Inno Setup 6). Lo compila .github/workflows/compilar.yml:
;   ISCC.exe /DVersion=1.4.0 instalador\Chivato.iss
; Va a Archivos de programa, donde solo escribe un administrador: el programa funciona con esos permisos.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Origen
  #define Origen "..\salida\Chivato"
#endif
#ifndef Destino
  #define Destino "..\salida"
#endif

[Setup]
AppId={{C5B7A0E4-3C1D-4E0B-9A57-6E2B9F4D8A13}
AppName=Chivato
AppVersion={#Version}
AppVerName=Chivato {#Version}
AppPublisher=Bogdan Turcu
AppPublisherURL=https://github.com/bogdanturcu13/Chivato
AppSupportURL=https://github.com/bogdanturcu13/Chivato/issues
AppUpdatesURL=https://github.com/bogdanturcu13/Chivato/releases
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Chivato
; Hasta la 1.3 iba a la carpeta AntiTelemetria: sin esto seguiría usándola.
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#Destino}
OutputBaseFilename=Chivato-Instalador
SetupIconFile=..\recursos\icon.ico
UninstallDisplayIcon={app}\Chivato.exe
UninstallDisplayName=Chivato
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "escritorio"; Description: "Crear un acceso directo en el escritorio"
Name: "arranque"; Description: "Arrancar con Windows y vigilar en segundo plano"; Flags: unchecked

; Lo que dejó el instalador cuando el programa se llamaba AntiTelemetria. Los datos los mueve «--migrar».
[InstallDelete]
Type: files; Name: "{autopf}\AntiTelemetria\AntiTelemetria.exe"
Type: files; Name: "{autopf}\AntiTelemetria\LICENSE"
Type: files; Name: "{autopf}\AntiTelemetria\LICENCIAS.txt"
Type: files; Name: "{autopf}\AntiTelemetria\unins000.*"
Type: dirifempty; Name: "{autopf}\AntiTelemetria"
Type: files; Name: "{autoprograms}\AntiTelemetria.lnk"
Type: files; Name: "{autodesktop}\AntiTelemetria.lnk"

[Files]
Source: "{#Origen}\Chivato.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENCIAS.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Chivato"; Filename: "{app}\Chivato.exe"
Name: "{autodesktop}\Chivato"; Filename: "{app}\Chivato.exe"; Tasks: escritorio

[Run]
Filename: "{app}\Chivato.exe"; Parameters: "--migrar"; Flags: runhidden
Filename: "{app}\Chivato.exe"; Parameters: "--arranque"; Flags: runhidden; Tasks: arranque
; La app pide administrador: sin runascurrentuser se abriría sin permisos y Windows daría el error 740.
Filename: "{app}\Chivato.exe"; Description: "Abrir Chivato"; Flags: nowait postinstall skipifsilent runascurrentuser

[Code]
// Cierra la copia que esté abierta, sea de donde sea: si no, al terminar se vería la versión antigua.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  R: Integer;
begin
  Result := '';
  ExtractTemporaryFile('Chivato.exe');
  Exec(ExpandConstant('{tmp}\Chivato.exe'), '--cerrar', '', SW_HIDE, ewWaitUntilTerminated, R);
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
  if (not Exec(ExpandConstant('{app}\Chivato.exe'), Orden, '', SW_HIDE, ewWaitUntilTerminated, R)) or (R <> 0) then
  begin
    if not UninstallSilent then
      MsgBox('No se han podido deshacer todos los cambios, así que el programa se queda instalado.' + #13#10#13#10 +
        'Ábrelo, usa Protección > Deshacer todos los cambios y vuelve a desinstalarlo.', mbError, MB_OK);
    Abort;
  end;
end;
