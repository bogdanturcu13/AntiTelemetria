# Seguridad

AntiTelemetria se ejecuta como administrador y cambia ajustes de Windows, así que los avisos de seguridad se toman en serio.

## Avisar de una vulnerabilidad

No abras una incidencia pública. Usa el aviso privado de GitHub: pestaña **Security** > **Report a vulnerability**. Indica la versión, los pasos para reproducirlo y el impacto.

## Medidas

- No instala controladores ni abre puertos.
- Las herramientas de Windows (`netsh`, `schtasks`, `sc`) se llaman por su ruta completa en System32.
- Las bibliotecas que carga durante la ejecución salen solo de System32. Algunas las carga Windows antes de que el programa empiece: por eso conviene tenerlo en una carpeta propia.
- Busca versiones nuevas en GitHub por HTTPS, pero no descarga ni ejecuta nada: solo abre la página de descarga.
- El arranque con Windows usa una copia en Archivos de programa, donde solo escribe un administrador.
- Las versiones las compila GitHub Actions desde este código, con suma SHA-256 y certificado de procedencia.
