# Privacidad

AntiTelemetria no recoge datos personales ni envía telemetría. No tiene cuentas, analíticas ni informes de fallos.

## Lo que se queda en tu PC

En `C:\ProgramData\AntiTelemetria\app` guarda los ajustes, el historial de tráfico (30 días) y las copias para deshacer los cambios. No salen de tu PC.

## Conexiones que hace

- **DNS inverso:** cuando no sabe el nombre de una IP, lo pregunta al DNS que tengas configurado en Windows.
- **Red de casa:** si abres esa pestaña, busca dispositivos en tu red local. Si configuras AdGuard Home, se conecta a la dirección que le des. La contraseña se guarda cifrada con Windows (DPAPI).

No busca actualizaciones ni se conecta a ningún servidor propio. El país de cada IP se calcula con tablas incluidas en el programa.
