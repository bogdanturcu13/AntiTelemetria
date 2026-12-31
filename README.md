# AntiTelemetria

App para Windows 10 y 11 que muestra en tiempo real el tráfico de cada programa, marca en rojo los rastreadores (telemetría, publicidad y analítica) y permite bloquearlos. Todos los cambios se pueden deshacer.

![Inicio de AntiTelemetria con datos de demostración](docs/inicio.png)

## Descarga

**[Descargar AntiTelemetria.exe](https://github.com/bogdanturcu13/AntiTelemetria/releases/latest/download/AntiTelemetria.exe)** (Windows 10 y 11, 64 bits)

1. Guárdalo en una carpeta propia, no en Descargas: Windows puede cargar bibliotecas que estén junto a un programa.
2. Abre `AntiTelemetria.exe` y acepta el permiso de administrador. Hace falta para ver el tráfico de todos los programas y para usar el Firewall.
3. El programa no está firmado, así que Windows puede avisar la primera vez: «Más información» y «Ejecutar de todas formas».

En [Releases](https://github.com/bogdanturcu13/AntiTelemetria/releases/latest) también está en zip, con las instrucciones y las licencias.

La app avisa cuando hay una versión nueva. No la descarga ni la instala por su cuenta, y se puede apagar en **Más > Ajustes**.

Para probarla con datos inventados y sin cambiar nada en el PC: `AntiTelemetria.exe --demo`.

### Comprobar la descarga

GitHub compila el ejecutable a partir del código de este repositorio. Puedes comprobarlo con [GitHub CLI](https://cli.github.com):

```powershell
gh attestation verify AntiTelemetria.exe --repo bogdanturcu13/AntiTelemetria
```

O compara el resultado de `Get-FileHash AntiTelemetria.exe` con `SHA256SUMS.txt`.

## Qué hace

| Pestaña | Contenido |
| --- | --- |
| **Inicio** | Cuánto se envía a rastreadores, qué empresas te rastrean más, qué aplicaciones usan la red y la actividad reciente. Desde aquí se bloquea una empresa o se deja una aplicación sin internet |
| **Actividad** | Los destinos de cada programa, con los nuevos marcados; un mapa con zoom, donde al pulsar un país se ven sus destinos; y el historial de hasta 30 días, comparado con el periodo anterior |
| **Protección** | Recomendaciones basadas en el tráfico de tu PC, con un botón para activarlas, y la lista de lo bloqueado. Cualquier bloqueo se puede quitar 10 minutos; después vuelve a activarse |

En **Más** están los ajustes, el botón para cortar internet y la **red de casa**: qué aparatos hay y, si tienes [AdGuard Home](https://github.com/AdguardTeam/AdGuardHome), qué envían.

La app avisa si una actualización de Windows desactiva alguna protección.

![Mapa de AntiTelemetria con datos de demostración](docs/mapa.png)

## Cómo funciona

- **Ver:** usa ETW, el sistema de eventos de Windows. No instala controladores. Registra el programa, la dirección y el tamaño, y no lee el contenido.
- **Bloquear:** reglas del Firewall de Windows y el archivo `hosts`.
- **Deshacer:** guarda el valor anterior de cada ajuste antes de cambiarlo. «Deshacer todos los cambios» lo restaura.
- **Consumo:** un solo proceso, unos 50 MB de memoria. No usa un navegador incrustado.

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
