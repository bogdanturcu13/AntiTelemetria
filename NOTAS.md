Novedades:

- **Aviso de versiones nuevas.** La app pregunta a GitHub al abrirse y una vez al día. Si hay una versión posterior, muestra un botón arriba y un aviso de Windows. No descarga ni instala nada sola, y se puede apagar en **Más > Ajustes**.
- **Descarga directa.** `AntiTelemetria.exe` está suelto, sin zip.
- Con «Arrancar con Windows» activado, abrir una versión nueva actualiza también la copia que se inicia con el sistema.

Las versiones 1.0.0 y 1.0.1 no avisan, así que esta hay que descargarla a mano. Cierra antes la que tengas abierta desde **Más > Cerrar programa**. Se conservan los ajustes, los bloqueos y el historial.

**Instalar:** guarda `AntiTelemetria.exe` en una carpeta propia y ábrelo. Pide permiso de administrador. No está firmado, así que Windows puede avisar la primera vez.

**Comprobar la descarga:** `gh attestation verify AntiTelemetria.exe --repo bogdanturcu13/AntiTelemetria`, o compara la suma con `SHA256SUMS.txt`.
