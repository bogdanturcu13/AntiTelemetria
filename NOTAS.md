**AntiTelemetria ahora se llama Chivato.** Hace lo mismo que antes: te chiva a dónde envían datos tus programas y te deja bloquearlo.

**Si ya la tenías,** abre `Chivato-Instalador.exe`. Sustituye a AntiTelemetria y conserva los ajustes, los bloqueos, el historial y las copias para deshacer los cambios. También cambia el nombre en el menú Inicio, el Firewall y el arranque con Windows.

AntiTelemetria 1.3.0 y anteriores no avisan de esta versión: el repositorio ha cambiado de dirección. Hay que descargarla una vez a mano; las siguientes ya las avisa Chivato.

`Chivato.exe` funciona sin instalar. Ninguno de los dos está firmado, así que Windows puede avisar la primera vez.

**Comprobar la descarga:** `gh attestation verify Chivato-Instalador.exe --repo bogdanturcu13/Chivato`, o compara la suma con `SHA256SUMS.txt`.
