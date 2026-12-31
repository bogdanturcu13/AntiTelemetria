# AntiTelemetria

Mira con quién habla tu PC y corta lo que no quieras. Es una app para Windows 10 y 11 que muestra en tiempo real el tráfico de cada programa, señala los rastreadores y los bloquea. Todo lo que cambia se puede deshacer.

![Inicio de AntiTelemetria con datos de demostración](docs/inicio.png)

## Descarga

En [Releases](https://github.com/bogdanturcu13/AntiTelemetria/releases/latest), el archivo `AntiTelemetria-windows-x64.zip`:

1. Descomprímelo en una carpeta propia.
2. Abre `AntiTelemetria.exe` y acepta el permiso de administrador. Hace falta para ver el tráfico de todos los programas y para usar el Firewall.
3. El programa no está firmado, así que Windows puede avisar la primera vez: «Más información» y «Ejecutar de todas formas».

Para verla sin que toque nada: `AntiTelemetria.exe --demo`.

### Comprobar la descarga

GitHub compila el zip a partir del código de este repositorio. Puedes comprobarlo con [GitHub CLI](https://cli.github.com):

```powershell
gh attestation verify AntiTelemetria-windows-x64.zip --repo bogdanturcu13/AntiTelemetria
```

O compara el resultado de `Get-FileHash AntiTelemetria-windows-x64.zip` con `SHA256SUMS.txt`.

## Qué hace

| Pestaña | Para qué sirve |
| --- | --- |
| **Inicio** | Cuánto se envía a rastreadores, qué empresas te rastrean más, qué aplicaciones usan la red y las últimas novedades. Con un clic bloqueas una empresa o dejas a una aplicación sin internet |
| **Actividad** | Con quién se conecta cada programa, con los sitios nuevos marcados; el mapa, donde al pulsar un país ves qué hay detrás; y el historial de 30 días, comparado con el periodo anterior |
| **Protección** | Un botón para activar lo recomendado según lo que ha visto en tu PC, y todo lo que está bloqueado. Puedes permitir algo 10 minutos y se vuelve a bloquear solo |

En **Más** están los ajustes, el botón para cortar internet y la **red de casa**: qué dispositivos hay y, si tienes [AdGuard Home](https://github.com/AdguardTeam/AdGuardHome), qué envían.

La app avisa si una actualización de Windows desactiva alguna protección.

![Mapa de AntiTelemetria con datos de demostración](docs/mapa.png)

## Cómo funciona

- **Ver:** usa ETW, el sistema de eventos de Windows. No instala controladores y no lee el contenido de las comunicaciones: solo programa, dirección y tamaño.
- **Bloquear:** reglas del Firewall de Windows y el archivo `hosts`.
- **Deshacer:** guarda el valor anterior de cada ajuste antes de cambiarlo. «Deshacer todos los cambios» lo restaura.
- **Ligera:** un solo proceso, sin navegador incrustado ni servidor web.

Windows Update, Defender, la Store y la cuenta de Microsoft no se bloquean.

## Límites

- Si un navegador usa su propio DNS cifrado, se salta el bloqueo por dominios. En Protección hay una opción para que use el de Windows.
- En Windows Home y Pro no se puede bajar del nivel de datos «obligatorios», así que se para el servicio y se le corta la salida.
- El país es el de registro de la IP y puede no coincidir con el del servidor.

## Compilar

Hacen falta Go, Rust (`x86_64-pc-windows-gnu`) y MinGW-w64. `./compilar.sh` deja el ejecutable en `target/x86_64-pc-windows-gnu/release/`.

El motor está en Go (`motor/`) y la interfaz en Rust con egui (`src/`). Las pruebas se ejecutan en Windows con cada cambio: captura real, bloqueo de aplicaciones y dominios, y que cada protección se aplica y se deshace.

## Privacidad, seguridad y licencia

No recoge ni envía datos: [PRIVACY.md](PRIVACY.md). Para avisar de un fallo de seguridad: [SECURITY.md](SECURITY.md).

Licencia [MIT](LICENSE). Componentes de terceros: [LICENCIAS.txt](LICENCIAS.txt).
