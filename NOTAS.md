Cambios respecto a la 1.0.0:

- Los rastreadores se marcan en rojo; antes, en naranja.
- «Desbloquear» sustituye a «Permitir» en lo que ya está bloqueado, para que no parezca un estado.
- En Inicio, el botón «Ver qué bloquear» lleva a las recomendaciones, y se explica para qué sirve el interruptor de cada aplicación.
- En Ajustes, cada opción muestra su explicación sin tener que desplegarla.
- Una aplicación deja de marcarse con «Te rastrea» cuando todos sus rastreadores están bloqueados.
- El mapa indica que los países se pueden pulsar.
- Textos revisados en toda la app, incluidos los avisos y los errores.

Se conservan los ajustes, los bloqueos y el historial de la 1.0.0. Para actualizar, cierra la app desde **Más > Cerrar programa** y sustituye la carpeta. Si usas «Arrancar con Windows», desactívalo y vuelve a activarlo para que se copie la versión nueva.

**Instalar:** descomprime `AntiTelemetria-windows-x64.zip` en una carpeta propia y abre `AntiTelemetria.exe`. Pide permiso de administrador. No está firmado, así que Windows puede avisar la primera vez.

**Comprobar la descarga:** `gh attestation verify AntiTelemetria-windows-x64.zip --repo bogdanturcu13/AntiTelemetria`, o compara la suma con `SHA256SUMS.txt`.
