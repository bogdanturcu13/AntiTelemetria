Primera versión pública.

- Tráfico de cada programa en tiempo real, con dominio, IP y país.
- Bloqueo de aplicaciones, dominios e IP, y un botón para cortar internet.
- Protecciones contra la telemetría de Windows, Office y navegadores, con aviso si una actualización las revierte.
- Recomendaciones según lo que ve en tu PC, que se activan con un botón.
- Quién te rastrea más, con un botón para bloquear cada empresa.
- Permitir algo 10 minutos: después se vuelve a bloquear solo.
- Aviso de los sitios nuevos, mapa con el detalle de cada país e historial de 30 días comparado con el periodo anterior.
- Todo se puede deshacer desde la propia app.

**Instalar:** descomprime `AntiTelemetria-windows-x64.zip` en una carpeta propia y abre `AntiTelemetria.exe`. Pide permiso de administrador. No está firmado, así que Windows puede avisar la primera vez.

**Comprobar la descarga:** `gh attestation verify AntiTelemetria-windows-x64.zip --repo bogdanturcu13/AntiTelemetria`, o compara la suma con `SHA256SUMS.txt`.
