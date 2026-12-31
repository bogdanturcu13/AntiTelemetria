# AntiTelemetria

Mira con quién habla tu PC y corta lo que no quieras. Es una app para Windows 10 y 11 que muestra en tiempo real el tráfico de cada programa, señala los rastreadores y los bloquea. Todo lo que cambia se puede deshacer.

![Panel de AntiTelemetria con datos de demostración](docs/panel.png)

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
| **Panel** | Tráfico en vivo, consumo de cada aplicación y un interruptor para dejarla sin internet |
| **Conexiones** | Todas las conexiones con su dominio, IP y país. Se filtran, se bloquean y se exportan a CSV |
| **Dominios** | Qué dominios consulta cada programa y cuántos intentos se han bloqueado |
| **Mapa** | A qué países van los datos |
| **Recomendaciones** | Qué conviene bloquear según lo que ha visto en tu PC, y qué puedes notar |
| **Historial** | Hasta 30 días |
| **Red de casa** | Qué dispositivos hay en tu red. Para ver y cortar lo que envían hace falta [AdGuard Home](https://github.com/AdguardTeam/AdGuardHome) |
| **Protección** | Telemetría de Windows, Office y navegadores, informes de errores y tareas de diagnóstico. Avisa si una actualización revierte algo |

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
