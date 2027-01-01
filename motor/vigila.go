package main

import (
	"fmt"
	"strings"
	"time"
)

// Vigilancia: comprueba que lo que activaste sigue aplicado. Las actualizaciones grandes de
// Windows a veces devuelven estos ajustes a su valor original.

type driftRow struct {
	ID    string   `json:"id"`
	Title string   `json:"title"`
	Items []string `json:"items"`
}

func (e *Engine) watch() {
	time.Sleep(45 * time.Second)
	for {
		e.check(true)
		time.Sleep(6 * time.Hour)
	}
}

// check compara el estado real con el elegido. auto: aplica el arreglo automático si está activado.
func (e *Engine) check(auto bool) []driftRow {
	e.ruleMu.Lock()
	e.mu.Lock()
	var ids []string
	for id := range e.st.Protect {
		ids = append(ids, id)
	}
	apps := map[string]string{}
	for id, n := range e.st.BlockApps {
		apps[id] = n
	}
	var ips []string
	for ip := range e.st.BlockIPs {
		ips = append(ips, ip)
	}
	hosts := e.st.Trackers || len(e.st.BlockDoms) > 0
	e.mu.Unlock()

	title := map[string]string{}
	for _, p := range protectList() {
		title[p.ID] = p.Title
	}
	l := []driftRow{}
	for _, id := range ids {
		it := []string{}
		if !e.demo {
			it = protectCheck(id)
		} else if id == "win" && demoDrift {
			it = []string{"Ajuste AllowTelemetry", "Servicio DiagTrack"}
		}
		if len(it) > 0 {
			l = append(l, driftRow{id, title[id], it})
		}
	}
	if hosts && !e.demo && !e.hostsOK() {
		l = append(l, driftRow{"hosts", "Dominios bloqueados", []string{"El archivo hosts ya no tiene los bloqueos"}})
	}
	var lost []string
	for id, n := range apps {
		if !e.demo && !fwExists(ruleName("app", id)) {
			lost = append(lost, "Falta la regla de "+n)
		}
	}
	for _, ip := range ips {
		if !e.demo && !fwExists(ruleName("ip", ip)) {
			lost = append(lost, "Falta la regla de la IP "+ip)
		}
	}
	if len(lost) > 0 {
		l = append(l, driftRow{"fw", "Bloqueos del Firewall", lost})
	}
	e.ruleMu.Unlock()

	e.mu.Lock()
	was := len(e.drift)
	e.drift, e.checked = l, time.Now().UnixMilli()
	fix := auto && e.st.AutoFix && len(l) > 0
	if len(l) > 0 && was == 0 && !fix {
		var t []string
		for _, d := range l {
			t = append(t, d.Title)
		}
		e.event("warn", "Se han desactivado protecciones: "+strings.Join(t, ", "), "")
		e.notify(tr("Se han desactivado protecciones"), trf("%s. Abre Chivato para volver a activarlas.", trList(strings.Join(t, ", "))))
	}
	e.mu.Unlock()
	if fix {
		if err := e.repair(); err == nil {
			e.mu.Lock()
			e.notify(tr("Protecciones restauradas"), tr("Se habían desactivado y el programa las ha vuelto a activar."))
			e.mu.Unlock()
		}
	}
	return l
}

// repair vuelve a aplicar lo revertido. La copia de seguridad original no se toca.
func (e *Engine) repair() error {
	e.mu.Lock()
	l := append([]driftRow{}, e.drift...)
	e.mu.Unlock()
	var errs []string
	e.ruleMu.Lock()
	for _, d := range l {
		var err error
		switch d.ID {
		case "hosts":
			e.mu.Lock()
			err = e.writeHosts()
			e.mu.Unlock()
		case "fw":
			e.mu.Lock()
			apps, ips := []string{}, []string{}
			for id := range e.st.BlockApps {
				apps = append(apps, id)
			}
			for ip := range e.st.BlockIPs {
				ips = append(ips, ip)
			}
			e.mu.Unlock()
			for _, id := range apps {
				path, svc, _ := strings.Cut(id, "|")
				if x := e.sys(func() error { return fwApp(ruleName("app", id), path, svc, true) }); x != nil {
					err = x
				}
			}
			for _, ip := range ips {
				if x := e.sys(func() error { return fwIP(ruleName("ip", ip), ip, true) }); x != nil {
					err = x
				}
			}
		default:
			err = e.sys(func() error { return protectApply(d.ID) })
		}
		if err != nil {
			errs = append(errs, err.Error())
		}
	}
	e.ruleMu.Unlock()
	if e.demo {
		demoDrift = false
	}
	left := e.check(false)
	if len(errs) > 0 {
		return fmt.Errorf("%s", strings.Join(errs, "; "))
	}
	if len(left) > 0 {
		return errT("Windows no ha aceptado todos los cambios; mira el detalle en Protección")
	}
	e.mu.Lock()
	e.event("block", "Protecciones activadas de nuevo", "")
	e.mu.Unlock()
	return nil
}

type notice struct {
	Title string `json:"title"`
	Text  string `json:"text"`
}

// notify encola un aviso de escritorio. Llamar con e.mu tomado.
func (e *Engine) notify(title, text string) {
	if e.st.NoNotify {
		return
	}
	select {
	case e.notices <- notice{title, text}:
	default:
	}
}

// nextNotice espera al siguiente aviso y junta los de aplicaciones nuevas que lleguen seguidos.
func (e *Engine) nextNotice() notice {
	n := <-e.notices
	if n.Title != newAppTitle {
		return n
	}
	names := []string{shown(n.Text)}
	t := time.After(5 * time.Second)
	for {
		select {
		case m := <-e.notices:
			if m.Title != newAppTitle {
				return m
			}
			names = append(names, shown(m.Text))
		case <-t:
			if len(names) == 1 {
				return notice{tr(newAppTitle), trf("%s se ha conectado por primera vez.", names[0])}
			}
			x := strings.Join(names[:min(3, len(names))], ", ")
			if len(names) > 3 {
				x = trf("%s y %d más", x, len(names)-3)
			}
			return notice{trf("%d aplicaciones nuevas con conexión", len(names)), x}
		}
	}
}

const newAppTitle = "Aplicación nueva con conexión"
