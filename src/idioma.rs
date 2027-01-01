//! Idioma de la ventana. Los textos están escritos en español en el código y aquí su traducción.
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        OnceLock,
    },
};

static INGLES: AtomicBool = AtomicBool::new(false);

pub fn ingles() -> bool {
    INGLES.load(Relaxed)
}
/// Lo decide el motor: lo elegido en Ajustes o, si no, el idioma de Windows.
pub fn poner(en: bool) {
    INGLES.store(en, Relaxed);
}

pub fn tr(es: &'static str) -> &'static str {
    static M: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    if !ingles() {
        return es;
    }
    M.get_or_init(|| EN.iter().copied().collect()).get(es).copied().unwrap_or(es)
}

/// Sustituye cada `{}` por su valor, en orden.
pub fn rellenar(s: &str, v: &[String]) -> String {
    let mut o = String::with_capacity(s.len() + 16);
    for (i, p) in s.split("{}").enumerate() {
        if i > 0 {
            o += v.get(i - 1).map_or("", |x| x);
        }
        o += p;
    }
    o
}

/// `format!` con el texto traducido. Solo admite `{}`.
#[macro_export]
macro_rules! trf {
    ($s:literal $(, $a:expr)+ $(,)?) => { $crate::idioma::rellenar($crate::idioma::tr($s), &[$($a.to_string()),+]) };
}

const EN: &[(&str, &str)] = &[
    ("Telemetría", "Telemetry"),
    ("Publicidad", "Advertising"),
    ("Analítica", "Analytics"),
    ("Red local", "Local network"),
    ("Normal", "Normal"),
    ("el día anterior", "the day before"),
    ("la semana anterior", "the week before"),
    ("los {} días anteriores", "the previous {} days"),
    ("Igual que {}", "Same as {}"),
    ("Más de 10 veces {}", "More than 10 times {}"),
    ("{} % más que {}", "{}% more than {}"),
    ("{} % menos que {}", "{}% less than {}"),
    ("Guardado en {}", "Saved to {}"),
    ("Todo restaurado. Reinicia el PC para completarlo.", "Everything restored. Restart your PC to finish."),
    ("No se ha podido deshacer todo: {}", "Some changes could not be undone: {}"),
    ("Bloqueado", "Blocked"),
    ("Desbloqueado", "Unblocked"),
    ("{} forma parte de Windows. Si la bloqueas pueden dejar de funcionar las actualizaciones, el antivirus u otras funciones.\n\nPuedes desbloquearla después.", "{} is part of Windows. If you block it, updates, the antivirus or other features may stop working.\n\nYou can unblock it later."),
    ("Bloquear de todas formas", "Block anyway"),
    ("Desbloqueado 10 minutos. Después se vuelve a bloquear.", "Unblocked for 10 minutes. After that it is blocked again."),
    ("Encendido", "On"),
    ("Apagado", "Off"),
    ("Internet está cortado para todo el PC.", "Internet is cut off for the whole PC."),
    ("Restablecer", "Restore"),
    ("Se han desactivado protecciones: {}.", "Some protections have been turned off: {}."),
    ("Volver a activar", "Turn back on"),
    ("La vigilancia está en pausa y no se registra el tráfico. Los bloqueos siguen activos.", "Monitoring is paused and traffic is not being recorded. Blocks are still active."),
    ("Reanudar", "Resume"),
    ("No se miden los datos: {}. Solo se ven las conexiones abiertas.", "Data is not being measured: {}. Only open connections are shown."),
    ("Cancelar", "Cancel"),
    ("Inicio", "Home"),
    ("Actividad", "Activity"),
    ("Protección", "Protection"),
    ("Más", "More"),
    ("Red de casa", "Home network"),
    ("Ajustes", "Settings"),
    ("Reanudar la vigilancia", "Resume monitoring"),
    ("Pausar la vigilancia", "Pause monitoring"),
    ("Cortar internet", "Cut off internet"),
    ("Todas las aplicaciones se quedarán sin conexión, también las llamadas y descargas en curso. Se restablece desde el aviso que aparece arriba o al cerrar el programa.", "Every app will lose its connection, including calls and downloads in progress. Restore it from the notice at the top or by quitting Chivato."),
    ("Cerrar programa", "Quit Chivato"),
    ("Dejará de registrarse el tráfico. Los bloqueos que hayas puesto siguen activos.", "Traffic will no longer be recorded. The blocks you have set stay active."),
    ("Descargar la {}", "Get {}"),
    ("Hay una versión nueva", "A new version is available"),
    ("Se abrirá GitHub para que descargues la versión {}.\n\nAbre el instalador cuando lo tengas: cierra esta versión y pone la nueva. Se conservan los bloqueos, los ajustes y el historial.", "GitHub will open so you can download version {}.\n\nOpen the installer once you have it: it closes this version and installs the new one. Your blocks, settings and history are kept."),
    ("Abrir GitHub", "Open GitHub"),
    ("Aplicando…", "Applying…"),
    ("Demostración: datos inventados", "Demo: made-up data"),
    ("Ver qué bloquear", "See what to block"),
    ("Sin envíos a rastreadores esta semana", "Nothing sent to trackers this week"),
    ("{} enviados a rastreadores esta semana", "{} sent to trackers this week"),
    ("No hay recomendaciones pendientes.", "No pending recommendations."),
    ("Hay 1 recomendación para reducirlos.", "There is 1 recommendation to reduce this."),
    ("Hay {} recomendaciones para reducirlos.", "There are {} recommendations to reduce this."),
    ("Datos de hoy", "Data today"),
    ("A rastreadores hoy", "To trackers today"),
    ("Intentos bloqueados hoy", "Attempts blocked today"),
    ("Tráfico ahora", "Traffic now"),
    ("Bajada", "Download"),
    ("Subida", "Upload"),
    ("Aplicaciones", "Apps"),
    ("Buscar", "Search"),
    ("Apaga una para dejarla sin internet", "Turn one off to cut its internet"),
    ("Quién te rastrea más", "Who tracks you most"),
    ("No se ha visto ningún rastreador esta semana.", "No trackers seen this week."),
    ("Rastreadores de {} desbloqueados", "{} trackers unblocked"),
    ("Rastreadores de {} bloqueados", "{} trackers blocked"),
    ("Se bloquearán los rastreadores de {}.\n\n{}\n\nSe puede deshacer.", "{} trackers will be blocked.\n\n{}\n\nYou can undo this."),
    ("Bloquear", "Block"),
    ("Desbloquear", "Unblock"),
    ("Actividad reciente", "Recent activity"),
    ("Todavía no hay actividad.", "No activity yet."),
    ("Esperando tráfico…", "Waiting for traffic…"),
    ("Ninguna aplicación coincide con la búsqueda.", "No app matches your search."),
    ("Internet para {}", "Internet for {}"),
    ("Sin internet", "No internet"),
    ("Te rastrea", "Tracks you"),
    ("Ver menos", "Show less"),
    ("Ver {} más", "Show {} more"),
    ("Cerrar detalle", "Close details"),
    ("Devolver internet", "Give internet back"),
    ("Quitar internet", "Cut its internet"),
    ("Devolver internet 10 minutos", "Give internet back for 10 minutes"),
    ("Últimos 2 minutos", "Last 2 minutes"),
    ("Destinos", "Destinations"),
    ("Sin conexiones recientes.", "No recent connections."),
    ("Más datos", "More details"),
    ("hoy", "today"),
    ("ayer", "yesterday"),
    ("hace {} días", "{} days ago"),
    ("{}, {} en total", "{}, {} in total"),
    ("A rastreadores", "To trackers"),
    ("Primera vez", "First seen"),
    ("Archivo", "File"),
    ("ahora", "now"),
    ("hace {} s", "{} s ago"),
    ("hace {} min", "{} min ago"),
    ("Conexiones", "Connections"),
    ("Mapa", "Map"),
    ("Historial", "History"),
    ("Hoy", "Today"),
    ("{} días", "{} days"),
    ("Solo rastreadores", "Trackers only"),
    ("nueva", "new"),
    ("Aplicación", "App"),
    ("Destino", "Destination"),
    ("País", "Country"),
    ("Datos", "Data"),
    ("Esperando conexiones…", "Waiting for connections…"),
    ("Ninguna conexión coincide con el filtro.", "No connection matches the filter."),
    ("Nueva", "New"),
    ("{} no se había conectado nunca a este sitio\n", "{} had never connected to this site before\n"),
    ("{} de {}", "{} ({})"),
    ("\nÚltima vez: {}", "\nLast seen: {}"),
    ("Tráfico", "Traffic"),
    ("Intentos bloqueados", "Attempts blocked"),
    ("Todavía no hay datos.", "No data yet."),
    ("Rastreadores", "Trackers"),
    ("Ningún rastreador detectado.", "No trackers detected."),
    ("Buscando…", "Searching…"),
    ("Buscar aparatos", "Find devices"),
    ("Desconectar", "Disconnect"),
    ("Desconectado", "Disconnected"),
    ("Aparatos conectados ahora", "Devices connected now"),
    ("No ha respondido ningún aparato.", "No device answered."),
    ("Sin nombre", "No name"),
    ("AdGuard Home todavía no ha recibido consultas. Comprueba que el router lo reparte como DNS.", "AdGuard Home has not received any queries yet. Check that your router hands it out as the DNS server."),
    ("{} consultas, {} a rastreadores, {} bloqueadas", "{} queries, {} to trackers, {} blocked"),
    ("{} consultas, {} bloqueadas", "{} queries, {} blocked"),
    ("Tu PC no recibe el tráfico de los demás aparatos, así que para verlo hace falta algo siempre encendido que haga de DNS de la casa, como una Raspberry Pi con AdGuard Home. Cuando lo tengas, conéctalo aquí: verás qué consulta cada aparato y podrás bloquearlo.", "Your PC does not receive traffic from your other devices. To see it you need something always on that acts as the DNS server for your home, such as a Raspberry Pi running AdGuard Home. Once you have it, connect it here to see what each device looks up and block it."),
    ("Dirección de AdGuard Home", "AdGuard Home address"),
    ("Usuario", "User name"),
    ("Contraseña", "Password"),
    ("Conectar", "Connect"),
    ("Qué hace: {}", "What it does: {}"),
    ("Ocultar", "Hide"),
    ("Mostrar", "Show"),
    ("Se han detectado cambios hechos con el script anterior. Ábrelo y elige «Revertir todo» antes de activar nada aquí.", "Changes made with the earlier script were found. Open it and choose \"Revertir todo\" before turning anything on here."),
    ("Activar lo recomendado", "Turn on recommended"),
    ("Se activará lo siguiente:\n\n{}\n\nSe puede deshacer.", "This will be turned on:\n\n{}\n\nYou can undo it."),
    ("Activar", "Turn on"),
    ("Protección activada", "Protection turned on"),
    ("Sin recomendaciones pendientes", "No pending recommendations"),
    ("Recomendaciones", "Recommendations"),
    ("Todos los rastreadores vistos esta semana están bloqueados.", "Every tracker seen this week is blocked."),
    ("Basadas en el tráfico de tu PC de esta semana.", "Based on your PC's traffic this week."),
    ("Aplicado: {}", "Done: {}"),
    ("Ignorar", "Ignore"),
    ("Protecciones", "Protections"),
    ("{} de {} activas", "{} of {} on"),
    ("Desactivado y restaurado", "Turned off and restored"),
    ("Activado", "Turned on"),
    ("Desactivado", "Turned off"),
    ("1 intento", "1 attempt"),
    ("{} intentos", "{} attempts"),
    ("Desbloqueado por ti", "Unblocked by you"),
    ("Bloqueos", "Blocked items"),
    ("ninguno", "none"),
    ("Bloquear ya", "Block now"),
    ("Desbloqueado {} min más", "Unblocked for {} more min"),
    ("Desbloquear 10 min", "Unblock for 10 min"),
    ("Pasado ese tiempo se vuelve a bloquear.", "After that it is blocked again."),
    ("ejemplo.com", "example.com"),
    ("Bloquear dominio", "Block domain"),
    ("Deshacer todos los cambios", "Undo all changes"),
    ("Se quitarán todos los bloqueos y Windows volverá a los valores que tenía antes de usar el programa. El historial se conserva.", "All blocks will be removed and Windows will go back to the values it had before you used Chivato. Your history is kept."),
    ("Deshacer todo", "Undo everything"),
    ("Mostrar las ignoradas ({})", "Show ignored ({})"),
    ("Arrancar con Windows", "Start with Windows"),
    ("Se copia a Archivos de programa y se inicia sin ventana.", "It is copied to Program Files and starts without a window."),
    ("Seguir vigilando al cerrar la ventana", "Keep monitoring when the window is closed"),
    ("Para volver a abrirla, pulsa el icono junto al reloj.", "To open it again, click the icon next to the clock."),
    ("Avisos de Windows", "Windows notifications"),
    ("Cuando una aplicación se conecta por primera vez, se desactiva una protección o hay una versión nueva.", "When an app connects for the first time, a protection is turned off or there is a new version."),
    ("Reactivar las protecciones si Windows las quita", "Turn protections back on if Windows removes them"),
    ("Se comprueba al arrancar y cada 6 horas.", "Checked at startup and every 6 hours."),
    ("Buscar actualizaciones", "Check for updates"),
    ("Pregunta a GitHub al abrir la app y una vez al día. Te avisa, pero no instala nada.", "Asks GitHub when the app opens and once a day. It tells you, but installs nothing."),
    ("Tema oscuro", "Dark theme"),
    ("Si lo apagas, la ventana usa fondo claro.", "If you turn it off, the window uses a light background."),
    ("Idioma", "Language"),
    ("Automático usa el idioma de Windows.", "Automatic uses the Windows language."),
    ("Automático", "Automatic"),
    ("Comprobar las protecciones", "Check protections"),
    ("Buscar actualizaciones ahora", "Check for updates now"),
    ("Exportar conexiones a CSV", "Export connections to CSV"),
    ("Versión {}", "Version {}"),
    ("Acercar", "Zoom in"),
    ("Alejar", "Zoom out"),
    ("Ver todo", "Show all"),
    ("Rueda: acercar. Arrastrar: mover. El país es el de registro de la IP; el servidor puede estar en otro.", "Wheel: zoom. Drag: move. The country is where the IP is registered; the server may be elsewhere."),
    ("Rueda: acercar. Arrastrar: mover.", "Wheel: zoom. Drag: move."),
    ("{}\nBajada {}\nSubida {}\nRastreadores {}", "{}\nDownload {}\nUpload {}\nTrackers {}"),
    ("\nAhora: {}", "\nNow: {}"),
    ("{}\nSin tráfico", "{}\nNo traffic"),
    ("Países", "Countries"),
    ("Pulsa uno para ver sus destinos", "Click one to see its destinations"),
    ("Todavía no hay tráfico de este periodo.", "No traffic for this period yet."),
    ("Ver todos los países", "Show all countries"),
    ("{} de bajada, {} de subida", "{} down, {} up"),
    ("Ningún rastreador en este periodo.", "No trackers in this period."),
    ("Sin detalle de este periodo.", "No details for this period."),
    ("{}\nBajada {}\nSubida {}\nRastreadores {}\nBloqueados {}", "{}\nDownload {}\nUpload {}\nTrackers {}\nBlocked {}"),
    ("Chivato: internet cortado", "Chivato: internet cut off"),
    ("Chivato: en pausa", "Chivato: paused"),
    ("Chivato: vigilando", "Chivato: monitoring"),
    ("Abrir Chivato", "Open Chivato"),
    ("Restablecer internet", "Restore internet"),
    ("No se puede abrir la ventana: {}", "The window cannot be opened: {}"),
    ("No se ha podido cambiar la conexión", "The connection could not be changed"),
    ("Internet cortado", "Internet cut off"),
    ("Ninguna aplicación tiene conexión. Se restablece desde este mismo icono o al cerrar el programa.", "No app has a connection. Restore it from this icon or by quitting Chivato."),
    ("Chivato sigue abierto", "Chivato is still running"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada texto marcado en el código tiene traducción, y no sobra ninguna.
    #[test]
    fn todo_traducido() {
        let src = [include_str!("ui.rs"), include_str!("graficas.rs"), include_str!("main.rs"), include_str!("bandeja.rs")].concat();
        let limpio = |s: &str| s.replace("\\n", "\n").replace("\\\"", "\"");
        let mut vistos = std::collections::HashSet::new();
        for ini in ["tr(\"", "trf!(\""] {
            for p in src.split(ini).skip(1) {
                let fin = p.char_indices().find(|&(i, c)| c == '"' && !p[..i].ends_with('\\')).unwrap().0;
                vistos.insert(limpio(&p[..fin]));
            }
        }
        let m: HashMap<&str, &str> = EN.iter().copied().collect();
        assert_eq!(m.len(), EN.len(), "hay textos repetidos");
        for v in &vistos {
            assert!(m.contains_key(v.as_str()), "sin traducir: {v}");
        }
        for (es, en) in EN {
            assert!(vistos.contains(*es), "ya no se usa: {es}");
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{es}");
        }
    }

    #[test]
    fn rellena_en_orden() {
        assert_eq!(rellenar("{} de {}!", &["a {}".into(), "b".into()]), "a {} de b!");
    }
}
