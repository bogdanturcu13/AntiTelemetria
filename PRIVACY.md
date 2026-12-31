# Privacidad

AntiTelemetria no recoge datos personales ni envía telemetría. No tiene cuentas, analíticas ni informes de fallos.

## Lo que se queda en tu PC

En `C:\ProgramData\AntiTelemetria\app` guarda los ajustes, el historial de tráfico, los sitios a los que se conecta cada aplicación y las copias para deshacer los cambios. El detalle se borra a los 30 días, los totales a los 60 y los sitios que dejan de usarse a los 90. No salen de tu PC.

## Conexiones que hace

- **DNS inverso:** cuando no sabe el nombre de una IP, lo pregunta al DNS que tengas configurado en Windows.
- **Red de casa:** si abres esa pestaña, busca aparatos en tu red local. Si configuras AdGuard Home, se conecta a la dirección que le des. La contraseña se guarda cifrada con Windows (DPAPI).
- **Actualizaciones:** al abrir la app y una vez al día pregunta a GitHub cuál es la última versión. No envía datos tuyos ni la versión que usas, aunque GitHub ve tu dirección IP, como en cualquier visita. Se apaga en Más > Ajustes.

No se conecta a ningún servidor propio. El país de cada IP se calcula con tablas incluidas en el programa.
