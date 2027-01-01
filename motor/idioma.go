package main

import (
	"fmt"
	"regexp"
	"strings"
	"sync"
	"sync/atomic"
)

// Los textos están escritos en español en el código y aquí su traducción. Lo que se guarda en disco
// (nombres de servicios, actividad) va siempre en español y se traduce al enseñarlo: así se puede
// cambiar de idioma sin perder nada. Los nombres de las reglas del Firewall no cambian nunca.

var english atomic.Bool

// setLang elige el idioma: es, en o, si está vacío, el de Windows.
func setLang(l string) { english.Store(l == "en" || l != "es" && windowsEnglish()) }

var windowsEnglish = systemEnglish // las pruebas lo fijan

func tr(es string) string {
	if english.Load() {
		if s, ok := en[es]; ok {
			return s
		}
	}
	return es
}

func trf(f string, a ...any) string { return fmt.Sprintf(tr(f), a...) }
func errT(f string, a ...any) error { return fmt.Errorf(tr(f), a...) }

// shown es el nombre de una aplicación tal como se enseña.
func shown(n string) string {
	if s, ok := strings.CutPrefix(n, "Servicio "); ok {
		return trf("Servicio %s", s)
	}
	if n == "Sistema de Windows" || n == "Proceso desconocido" {
		return tr(n)
	}
	return n
}

// trList traduce una lista de títulos separados por comas.
func trList(s string) string {
	l := strings.Split(s, ", ")
	for i := range l {
		l[i] = tr(l[i])
	}
	return strings.Join(l, ", ")
}

func (e *Engine) shownDrift() []driftRow {
	l := make([]driftRow, len(e.drift))
	for i, d := range e.drift {
		l[i] = driftRow{d.ID, tr(d.Title), d.Items}
	}
	return l
}

// Textos de la actividad reciente, del más concreto al más general.
var evFormats = []string{
	"%s se conecta por primera vez", "%s se ha actualizado y se ha vuelto a bloquear", "%s se ha vuelto a bloquear",
	"Has bloqueado la telemetría de %s", "Has bloqueado el seguimiento de %s", "Has bloqueado la publicidad de %s",
	"Has bloqueado %s", "Has desbloqueado %s", "IP %s bloqueada", "IP %s permitida",
	"Conexión cortada para todo el PC", "Conexión restablecida", "Protecciones activadas de nuevo",
	"Rastreadores de %s bloqueados", "Se han desactivado protecciones: %s", "%s desbloqueado durante %s minutos",
	"%s bloqueado", "%s permitido",
}

var evPatterns = sync.OnceValue(func() (l []*regexp.Regexp) {
	for _, f := range evFormats {
		l = append(l, regexp.MustCompile("^"+strings.ReplaceAll(f, "%s", "(.+)")+"$"))
	}
	return
})

func evText(s string) string {
	if !english.Load() {
		return s
	}
	for i, r := range evPatterns() {
		m := r.FindStringSubmatch(s)
		if m == nil {
			continue
		}
		a := make([]any, len(m)-1)
		for j, x := range m[1:] {
			if a[j] = shown(x); a[j] == x {
				a[j] = trList(x)
			}
		}
		return trf(evFormats[i], a...)
	}
	return s
}

var en = map[string]string{
	"no se ha podido conectar con GitHub":             "could not connect to GitHub",
	"GitHub no ha indicado cuál es la última versión": "GitHub did not say which version is the latest",
	"Versión %s disponible":                           "Version %s available",
	"Abre Chivato para descargarla.":                  "Open Chivato to download it.",
	"no hay ninguna versión nueva":                    "there is no new version",
	"Hacen falta permisos de administrador para ver el tráfico de todas las aplicaciones.":                       "Administrator rights are needed to see the traffic of every app.",
	"Hacen falta permisos de administrador.":                                                                     "Administrator rights are needed.",
	"No se puede abrir la configuración: %s":                                                                     "The settings cannot be opened: %s",
	"No se ha podido restablecer la conexión: %s\nBorra la regla «Chivato corte: todo» del Firewall de Windows.": "The connection could not be restored: %s\nDelete the rule \"Chivato corte: todo\" from Windows Firewall.",
	"Todas las protecciones siguen activas.":                                                                     "All protections are still on.",
	"Hay protecciones desactivadas. Puedes activarlas desde el aviso de arriba.":                                 "Some protections are off. You can turn them on from the notice at the top.",
	"La ventana se ha cerrado, pero sigue vigilando. Está en el icono junto al reloj (o en la flecha ^). Para cerrarla del todo: botón derecho > Cerrar programa.": "The window is closed, but Chivato keeps monitoring from the icon next to the clock (or behind the ^ arrow). To quit: right-click > Quit Chivato.",
	"La demostración no busca actualizaciones.": "The demo does not check for updates.",
	"Tienes la última versión.":                 "You have the latest version.",
	"Hay una versión nueva: la %s.":             "There is a new version: %s.",
	"petición desconocida":                      "unknown request",
	"Otras":                                     "Others",
	"Rastreadores conocidos":                    "Known trackers",
	"Bloquea %d dominios de analítica, publicidad y telemetría para todas las aplicaciones, mediante el archivo hosts.": "Blocks %d analytics, advertising and telemetry domains for every app, using the hosts file.",
	"Algunas webs pueden pedirte que desactives el bloqueador. Puedes permitir un dominio suelto desde Bloqueos.":       "Some websites may ask you to turn off your blocker. You can allow a single domain from Blocked items.",
	"no se puede guardar el archivo: %w": "the file cannot be saved: %w",
	"Aplicación":                         "App",
	"Destino":                            "Destination",
	"Puerto":                             "Port",
	"Protocolo":                          "Protocol",
	"Tipo":                               "Type",
	"Empresa":                            "Company",
	"Bajada (bytes)":                     "Download (bytes)",
	"Subida (bytes)":                     "Upload (bytes)",
	"Primera vez":                        "First seen",
	"Última vez":                         "Last seen",
	"Telemetría":                         "Telemetry",
	"Publicidad":                         "Advertising",
	"Analítica":                          "Analytics",
	"Red local":                          "Local network",
	"Pueden dejar de llegar mensajes dentro de la aplicación.":       "Messages inside the app may stop arriving.",
	"Alguna web puede tardar más o verse distinta.":                  "Some websites may load more slowly or look different.",
	"Alguna web puede tardar más en cargar.":                         "Some websites may take longer to load.",
	"Algunos enlaces que abren aplicaciones pueden fallar.":          "Some links that open apps may fail.",
	"La aplicación puede no recibir funciones nuevas.":               "The app may not get new features.",
	"Algunas webs pueden fallar, por ejemplo los avisos de cookies.": "Some websites may break, for example their cookie notices.",
	"%s y %d más": "%s and %d more",
	"%s y %s":     "%s and %s",
	"Windows trae activado un servicio que envía datos de uso a Microsoft.":        "Windows comes with a service turned on that sends usage data to Microsoft.",
	"El servicio de diagnóstico de Windows ha movido %s esta semana.":              "The Windows diagnostics service has moved %s this week.",
	"Se han visto envíos a %d direcciones de telemetría de Microsoft esta semana.": "Data was sent to %d Microsoft telemetry addresses this week.",
	"Bloquear la telemetría de Windows":                                            "Block Windows telemetry",
	"Windows Update, Defender y la Store siguen funcionando.":                      "Windows Update, Defender and the Store keep working.",
	"Activar":                             "Turn on",
	"Bloquear los rastreadores conocidos": "Block known trackers",
	"Esta semana se han usado %d de los %d dominios de la lista, como %s.": "%d of the %d domains on the list were used this week, such as %s.",
	"Alguna web puede pedirte que desactives el bloqueador.":               "Some websites may ask you to turn off your blocker.",
	"Alguna aplicación":                         "An app",
	"datos de uso y errores":                    "usage and error data",
	"datos de seguimiento":                      "tracking data",
	"datos para publicidad":                     "advertising data",
	"%s envía %s a %s":                          "%s sends %s to %s",
	"%s envían %s a %s":                         "%s send %s to %s",
	"%s envía %s a sus propios servidores":      "%s sends %s to its own servers",
	"%s: %s esta semana":                        "%s: %s this week",
	"Bloquear la telemetría de %s":              "Block %s telemetry",
	"Bloquear el seguimiento de %s":             "Block %s tracking",
	"Bloquear la publicidad de %s":              "Block %s advertising",
	"Bloquear":                                  "Block",
	"No se conocen efectos visibles.":           "No known visible effects.",
	"Aplicar los bloqueos también al navegador": "Apply blocks to the browser too",
	"%s se salta el DNS de Windows, así que los bloqueos de dominios no funcionan en él.":          "%s bypasses Windows DNS, so domain blocks do not work in it.",
	"%s se saltan el DNS de Windows, así que los bloqueos de dominios no funcionan en ellos.":      "%s bypass Windows DNS, so domain blocks do not work in them.",
	"Tu operadora podrá ver qué dominios visitas, salvo que cifres el DNS en Windows.":             "Your internet provider will be able to see which domains you visit, unless you encrypt DNS in Windows.",
	"Desactivar las tareas de diagnóstico":                                                         "Turn off diagnostic tasks",
	"Preparan en segundo plano los datos que Windows envía.":                                       "They prepare the data Windows sends, in the background.",
	"Apagar la publicidad personalizada":                                                           "Turn off personalized advertising",
	"Windows usa un identificador tuyo para personalizar anuncios y sugerencias.":                  "Windows uses an identifier of yours to personalize ads and suggestions.",
	"esa recomendación ya no está disponible":                                                      "that recommendation is no longer available",
	"parte de los cambios ha fallado: %s":                                                          "some of the changes failed: %s",
	"el archivo %s está dañado: %w":                                                                "the file %s is damaged: %w",
	"no conozco esa aplicación":                                                                    "that app is not known",
	"%s es parte del núcleo de Windows y no se puede bloquear como aplicación; bloquea el destino": "%s is part of the Windows core and cannot be blocked as an app; block the destination instead",
	"este proceso aloja varios servicios de Windows a la vez; bloquea el destino en su lugar":      "this process hosts several Windows services at once; block the destination instead",
	"sin el servicio %s te quedarías sin conexión, así que no se bloquea":                          "without the %s service you would lose your connection, so it is not blocked",
	"la IP %q no es válida":                                                                        "the IP %q is not valid",
	"el dominio %q no es válido":                                                                   "the domain %q is not valid",
	"Defender revierte los bloqueos de dominios de Microsoft; usa las opciones de Protección o bloquea la aplicación que lo consulta": "Defender reverts blocks on Microsoft domains; use the options in Protection or block the app that looks it up",
	"el bloque de Chivato en el archivo hosts está incompleto; revísalo a mano":                                                       "Chivato's block in the hosts file is incomplete; check it by hand",
	"no se puede leer el archivo hosts: %w":                                 "the hosts file cannot be read: %w",
	"no se puede escribir el archivo hosts (¿lo protege el antivirus?): %w": "the hosts file cannot be written (is the antivirus protecting it?): %w",
	"no se pudo guardar la copia de seguridad, no se ha cambiado nada: %w":  "the backup could not be saved, nothing was changed: %w",
	"Windows no deja iniciar la captura (%v)":                               "Windows does not allow the capture to start (%v)",
	"no se pudo activar una fuente de datos (%v)":                           "a data source could not be turned on (%v)",
	"no se pudo abrir la captura (%v)":                                      "the capture could not be opened (%v)",
	"la captura se ha detenido (código %d); reintentando":                   "the capture has stopped (code %d); retrying",
	"AdGuard Home no responde en %s":                                        "AdGuard Home is not answering at %s",
	"AdGuard Home rechaza el usuario o la contraseña":                       "AdGuard Home rejects the user name or password",
	"en %s no parece haber un AdGuard Home (código %d)":                     "there does not seem to be an AdGuard Home at %s (code %d)",
	"respuesta inesperada de AdGuard Home":                                  "unexpected answer from AdGuard Home",
	"la dirección no es válida; escribe algo como 192.168.1.5:3000":         "the address is not valid; type something like 192.168.1.5:3000",
	"en %s no parece haber un AdGuard Home":                                 "there does not seem to be an AdGuard Home at %s",
	"no se puede leer la contraseña guardada; vuelve a conectar":            "the saved password cannot be read; connect again",
	"aparato no válido":                                                     "device not valid",
	"dominio no válido":                                                     "domain not valid",
	"no hay conexión con AdGuard Home":                                      "not connected to AdGuard Home",
	"No se han podido traer los ajustes de AntiTelemetria: %w":              "The AntiTelemetria settings could not be brought over: %w",
	"Telemetría de Windows":                                                 "Windows telemetry",
	"Para el servicio de datos de diagnóstico y le corta la salida a internet, a él y a los programas que los preparan.":          "Stops the diagnostic data service and cuts off internet access for it and for the programs that prepare the data.",
	"En Windows Home y Pro, Microsoft no permite bajar del nivel de datos «obligatorios»; por eso además se bloquea el servicio.": "On Windows Home and Pro, Microsoft does not allow going below the \"required\" data level; that is why the service is blocked too.",
	"Tareas programadas de diagnóstico":                                                  "Scheduled diagnostic tasks",
	"Desactiva las tareas que recopilan datos de uso y compatibilidad en segundo plano.": "Turns off the tasks that collect usage and compatibility data in the background.",
	"Publicidad y personalización":                                                       "Advertising and personalization",
	"Apaga el identificador de publicidad, las sugerencias basadas en diagnósticos, el historial de actividad y el envío de lo que escribes.": "Turns off the advertising ID, suggestions based on diagnostics, activity history and the sending of what you type.",
	"Informes de errores": "Error reports",
	"Windows deja de enviar a Microsoft los informes de programas que fallan.": "Windows stops sending Microsoft the reports of programs that crash.",
	"Informes de los navegadores":                                                                  "Browser reports",
	"Apaga el envío de datos de uso de Edge, Chrome y Firefox.":                                    "Turns off the sending of usage data from Edge, Chrome and Firefox.",
	"Los navegadores mostrarán «Gestionado por tu organización». Reinícialos para que se aplique.": "Browsers will show \"Managed by your organization\". Restart them to apply it.",
	"Que los navegadores usen el DNS de Windows":                                                   "Make browsers use Windows DNS",
	"Edge, Chrome y Firefox suelen resolver los dominios por su cuenta y se saltan los bloqueos. Con esto se ven y se bloquean sus dominios.":                       "Edge, Chrome and Firefox often resolve domains on their own and bypass the blocks. With this, their domains are shown and blocked.",
	"Desactiva el DNS cifrado propio del navegador: salvo que cifres el DNS en Windows, tu operadora podrá ver los dominios que visitas. Reinicia los navegadores.": "Turns off the browser's own encrypted DNS: unless you encrypt DNS in Windows, your internet provider will be able to see the domains you visit. Restart your browsers.",
	"Office y herramientas de desarrollo":                                     "Office and developer tools",
	"Apaga la telemetría de Office, PowerShell y .NET.":                       "Turns off telemetry in Office, PowerShell and .NET.",
	"Servicio %s: desactivado":                                                "Service %s: disabled",
	"Tarea %s: desactivada":                                                   "Task %s: disabled",
	"Firewall: servicio %s sin salida":                                        "Firewall: service %s has no outbound access",
	"Firewall: %s sin salida":                                                 "Firewall: %s has no outbound access",
	"Registro %s\\%s\\%s = %v":                                                "Registry %s\\%s\\%s = %v",
	"protección desconocida: %s":                                              "unknown protection: %s",
	"no se puede leer %s: %w":                                                 "cannot read %s: %w",
	"la copia de seguridad de «%s» no se puede leer":                          "the backup of \"%s\" cannot be read",
	"nombre no válido para una regla":                                         "not a valid name for a rule",
	"Dominios bloqueados":                                                     "Blocked domains",
	"Bloqueos del Firewall":                                                   "Firewall blocks",
	"Se han desactivado protecciones":                                         "Protections have been turned off",
	"%s. Abre Chivato para volver a activarlas.":                              "%s. Open Chivato to turn them back on.",
	"Protecciones restauradas":                                                "Protections restored",
	"Se habían desactivado y el programa las ha vuelto a activar.":            "They had been turned off and Chivato has turned them back on.",
	"Windows no ha aceptado todos los cambios; mira el detalle en Protección": "Windows did not accept all the changes; see the details in Protection",
	"%s se ha conectado por primera vez.":                                     "%s has connected for the first time.",
	"%d aplicaciones nuevas con conexión":                                     "%d new apps connected",
	"Aplicación nueva con conexión":                                           "New app connected",
	"ayer":                                                                    "yesterday",
	"hoy":                                                                     "today",
	"no se han visto rastreadores de %s esta semana":                          "no %s trackers were seen this week",
	"%s no está bloqueado":                                                    "%s is not blocked",
	"Sistema de Windows":                                                      "Windows system",
	"Proceso desconocido":                                                     "Unknown process",
	"Servicio %s":                                                             "%s service",
	"%s bloqueado %d veces":                                                   "%s blocked %d times",
	"%s se conecta por primera vez":                                           "%s connected for the first time",
	"%s se ha actualizado y se ha vuelto a bloquear":                          "%s was updated and is blocked again",
	"%s se ha vuelto a bloquear":                                              "%s is blocked again",
	"Has bloqueado la telemetría de %s":                                       "You blocked %s telemetry",
	"Has bloqueado el seguimiento de %s":                                      "You blocked %s tracking",
	"Has bloqueado la publicidad de %s":                                       "You blocked %s advertising",
	"Has bloqueado %s":                                                        "You blocked %s",
	"Has desbloqueado %s":                                                     "You unblocked %s",
	"IP %s bloqueada":                                                         "IP %s blocked",
	"IP %s permitida":                                                         "IP %s allowed",
	"Conexión cortada para todo el PC":                                        "Connection cut off for the whole PC",
	"Conexión restablecida":                                                   "Connection restored",
	"Protecciones activadas de nuevo":                                         "Protections turned on again",
	"Rastreadores de %s bloqueados":                                           "%s trackers blocked",
	"Se han desactivado protecciones: %s":                                     "Protections turned off: %s",
	"%s desbloqueado durante %s minutos":                                      "%s unblocked for %s minutes",
	"%s bloqueado":                                                            "%s blocked",
	"%s permitido":                                                            "%s allowed",
}
