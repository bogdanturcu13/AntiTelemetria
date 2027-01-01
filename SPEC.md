# Especificación de Chivato

Describe qué tiene que hacer la app y cómo debe comportarse. Corresponde a la versión 1.5.0. Hasta la 1.3.0 se llamaba AntiTelemetria.

> Los requisitos se fueron definiendo y ajustando durante el desarrollo, en conversación con Claude, que escribió el código. Este documento los reúne. A partir de aquí, los cambios de comportamiento se anotan primero en este archivo.

## Objetivo

Ver a dónde envía datos un PC con Windows y cortar la telemetría, tanto la de Windows como la de las demás aplicaciones, sin estropear el sistema.

**Para quién:** cualquier persona con Windows 10 u 11 de 64 bits, sin conocimientos de redes.

## Principios

1. **Todo se puede deshacer.** Antes de cambiar un ajuste se guarda su valor anterior.
2. **Lo esencial de Windows no se bloquea:** Windows Update, Defender, la Store y la cuenta de Microsoft.
3. **La app no recoge ni envía datos del usuario.**
4. **Consumo bajo.** Un solo proceso y sin navegador incrustado.
5. **Interfaz sencilla.** Tres pestañas y un menú; lo avanzado queda en segundo plano.

## Requisitos

### Ver el tráfico

- **V1.** Muestra en tiempo real el tráfico de cada programa, con su nombre y su icono.
- **V2.** Marca en rojo los programas y destinos que son rastreadores: telemetría, publicidad o analítica.
- **V3.** Al pulsar un programa se ven sus destinos.
- **V4.** De cada conexión enseña el dominio, el país y los datos enviados y recibidos. No lee el contenido.
- **V5.** Un mapa muestra a qué países van los datos. Se acerca con la rueda, y al pulsar un país se ven sus destinos.
- **V6.** El historial llega a 30 días y se compara con el periodo anterior.
- **V7.** Indica qué empresas rastrean más.

### Bloquear

- **B1.** Un interruptor deja un programa sin internet.
- **B2.** Se puede bloquear un destino concreto o los rastreadores de una empresa.
- **B3.** Recomienda qué bloquear según el tráfico del propio PC y explica por qué. Un botón activa todo lo recomendado, después de confirmarlo.
- **B4.** Cualquier bloqueo se puede quitar 10 minutos; después vuelve a activarse solo.
- **B5.** Un botón corta toda la conexión a internet.
- **B6.** Cuenta los intentos bloqueados.

### Protecciones

- **P1.** Ocho protecciones que se activan por separado: rastreadores conocidos, telemetría de Windows, tareas de diagnóstico, publicidad y personalización, informes de errores, informes de los navegadores, DNS de los navegadores, y Office y herramientas de desarrollo.
- **P2.** Comprueba al arrancar y cada 6 horas que siguen activas, y avisa si Windows desactiva alguna.
- **P3.** Solo las reactiva por su cuenta si el usuario lo ha elegido.
- **P4.** «Deshacer todos los cambios» restaura los valores anteriores.

### Red de casa

- **R1.** Lista los aparatos conectados a la red local.
- **R2.** Con AdGuard Home, muestra también qué consultan esos aparatos. Sin él, la app solo ve el tráfico de este PC.

### Instalación y uso diario

- **I1.** Se instala como un programa normal y también funciona como ejecutable suelto.
- **I2.** Al cerrar la ventana sigue vigilando desde el icono junto al reloj. Se puede cambiar en Ajustes.
- **I3.** Al actualizar conserva ajustes, bloqueos, historial y las copias para deshacer. También al pasar de AntiTelemetria a Chivato, sin que nada quede sin bloquear por el camino.
- **I4.** Al desinstalar pregunta si se quitan también los bloqueos.
- **I5.** Avisa de versiones nuevas, pero no las descarga ni las instala.
- **I6.** Tiene tema claro y oscuro.
- **I7.** Está en español y en inglés, también el instalador. Usa español si Windows está en español, catalán, gallego o euskera, e inglés en los demás casos. Se puede cambiar en Ajustes sin reiniciar y sin perder datos. Lo que se guarda en el PC y los nombres de las reglas del Firewall no dependen del idioma.
- **I8.** El modo `--demo` usa datos inventados y no cambia nada en el PC.

## Fuera de alcance

- Leer el contenido del tráfico o descifrar HTTPS.
- Instalar controladores.
- Ver el tráfico de otros aparatos sin AdGuard Home.
- Sustituir a un antivirus.

## Límites conocidos

- Un navegador con DNS cifrado propio se salta el bloqueo por dominios, salvo que se active la protección de DNS.
- En Windows Home y Pro no se puede bajar del nivel de datos «obligatorios». Por eso se para el servicio y se le corta la salida.
- El país es el de registro de la IP y puede no coincidir con el del servidor.
- El instalador y el ejecutable no están firmados.

## Diseño técnico

| Parte | Elección |
| --- | --- |
| Captura | ETW, el sistema de eventos de Windows |
| Bloqueo | Firewall de Windows y archivo `hosts` |
| Motor | Go (`motor/`) |
| Interfaz | Rust con egui (`src/`) |
| Datos | Solo en el PC, en `C:\ProgramData\Chivato\app` |
| Instalador | Inno Setup |

## Criterios de aceptación

Una versión solo se publica si GitHub Actions comprueba en un Windows real que:

1. Captura tráfico de verdad.
2. Bloquea aplicaciones y dominios.
3. Las protecciones se aplican y se deshacen.
4. La app se abre y no se cierra sola.
5. Se instala, se actualiza y se desinstala sin dejar restos.
6. Al instalarse encima de AntiTelemetria 1.3.0 mantiene los bloqueos y no deja nada con el nombre anterior.
7. Ningún texto marcado para traducir se queda sin su versión en inglés.

Las descargas se publican con sumas SHA-256 y certificado de procedencia.

**Se revisa a mano:** el aspecto de la interfaz, los iconos y que la app se abra al terminar el instalador.
