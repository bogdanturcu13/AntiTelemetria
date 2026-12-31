**Ahora se instala como un programa normal.** El instalador la pone en Archivos de programa, con acceso en el menú Inicio y en la lista de aplicaciones de Windows, desde donde se desinstala. Al desinstalarla puedes quitar también los bloqueos y dejar Windows como estaba.

**Al cerrar la ventana sigue vigilando en segundo plano.** Antes venía desactivado y cerrar la ventana cerraba el programa.

- Para volver a verla, pulsa el icono junto al reloj. Puede estar dentro de la flecha **^**.
- Para cerrarla del todo: botón derecho en el icono > **Cerrar programa**.
- Si prefieres lo de antes: **Más > Ajustes > Seguir vigilando al cerrar la ventana**.

**Cada aplicación sale con su logotipo,** también las de la Microsoft Store y los programas auxiliares. Antes algunas mostraban solo una letra.

**Si ya la usabas,** abre `AntiTelemetria-Instalador.exe`: cierra la versión anterior y conserva los ajustes, los bloqueos y el historial. Después puedes borrar el `.exe` antiguo.

`AntiTelemetria.exe` sigue disponible para usarla sin instalar. Ninguno de los dos está firmado, así que Windows puede avisar la primera vez.

**Comprobar la descarga:** `gh attestation verify AntiTelemetria-Instalador.exe --repo bogdanturcu13/AntiTelemetria`, o compara la suma con `SHA256SUMS.txt`.
