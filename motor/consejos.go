package main

import (
	"fmt"
	"sort"
	"strings"
	"time"
)

// Recomendaciones: salen de lo que se ha visto de verdad en este PC en los últimos 7 días.

type advice struct {
	ID     string   `json:"id"`
	Title  string   `json:"title"`
	Why    string   `json:"why"`
	Effect string   `json:"effect"`
	Safe   bool     `json:"safe"`
	Button string   `json:"button"`
	Doms   []string `json:"doms"`
	Prot   string   `json:"prot"`
	Bytes  uint64   `json:"bytes"`
	what   string   // lo que se apunta en la actividad, sin traducir
}

// Qué puede notar el usuario al bloquear cada servicio. Sin entrada: nada visible conocido.
var sideEffects = map[string]string{
	"braze.com":            "Pueden dejar de llegar mensajes dentro de la aplicación.",
	"optimizely.com":       "Alguna web puede tardar más o verse distinta.",
	"segment.com":          "Alguna web puede tardar más en cargar.",
	"segment.io":           "Alguna web puede tardar más en cargar.",
	"branch.io":            "Algunos enlaces que abren aplicaciones pueden fallar.",
	"statsigapi.net":       "La aplicación puede no recibir funciones nuevas.",
	"googletagmanager.com": "Algunas webs pueden fallar, por ejemplo los avisos de cookies.",
	"posthog.com":          "La aplicación puede no recibir funciones nuevas.",
}

// Dominios que hacen algo más que rastrear: no se recomienda bloquearlos.
var neverAdvise = map[string]bool{"graph.instagram.com": true}

func lookup[T any](m map[string]T, d string) (v T, ok bool) {
	for s := d; s != ""; {
		if v, ok = m[s]; ok {
			return
		}
		i := strings.IndexByte(s, '.')
		if i < 0 {
			break
		}
		s = s[i+1:]
	}
	return
}

func size(n uint64) string {
	u := []string{"B", "KB", "MB", "GB", "TB"}
	v, i := float64(n), 0
	for v >= 999.5 && i < 4 {
		v /= 1000
		i++
	}
	if v < 9.95 && i > 0 {
		s := strings.TrimSuffix(fmt.Sprintf("%.1f", v), ".0")
		if !english.Load() {
			s = strings.Replace(s, ".", ",", 1)
		}
		return s + " " + u[i]
	}
	return fmt.Sprintf("%.0f %s", v, u[i])
}

func list(l []string, max int) string {
	if len(l) > max {
		return trf("%s y %d más", strings.Join(l[:max], ", "), len(l)-max)
	}
	if len(l) > 1 {
		return trf("%s y %s", strings.Join(l[:len(l)-1], ", "), l[len(l)-1])
	}
	return strings.Join(l, "")
}

func isBrowser(n string) bool {
	n = strings.ToLower(n)
	for _, b := range []string{"chrome", "edge", "firefox", "brave", "opera", "vivaldi"} {
		if strings.Contains(n, b) {
			return true
		}
	}
	return false
}

func (e *Engine) advise() []advice {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := time.Now()
	doms := map[string]uint64{}
	for i := 0; i < 7; i++ {
		for d, s := range e.st.DayTrk[now.AddDate(0, 0, -i).Format("2006-01-02")] {
			doms[d] += s.Trk
		}
	}
	// Lo consultado en esta sesión cuenta aunque no haya dado tiempo a medir bytes.
	for d, x := range e.doms {
		if x.Cat != "" {
			doms[d] += 0
		}
	}
	on := func(id string) bool { _, ok := e.st.Protect[id]; return ok }
	l := []advice{}
	add := func(a advice) {
		if a.Doms == nil {
			a.Doms = []string{} // null no es una lista para la ventana
		}
		if !e.st.Ignored[a.ID] {
			l = append(l, a)
		}
	}

	// Protecciones de Windows
	var diag, ms uint64
	msN := 0
	for d, b := range doms {
		if c, o := classify(d); o == "Microsoft" && c == "tele" {
			ms += b
			msN++
		}
	}
	for i := 0; i < 7; i++ {
		if s := e.st.DayApps[now.AddDate(0, 0, -i).Format("2006-01-02")]["Servicio DiagTrack"]; s != nil {
			diag += s.Down + s.Up
		}
	}
	if !on("win") {
		why := tr("Windows trae activado un servicio que envía datos de uso a Microsoft.")
		if diag > 0 {
			why = trf("El servicio de diagnóstico de Windows ha movido %s esta semana.", size(diag))
		} else if msN > 0 {
			why = trf("Se han visto envíos a %d direcciones de telemetría de Microsoft esta semana.", msN)
		}
		add(advice{ID: "prot:win", Title: tr("Bloquear la telemetría de Windows"), Why: why, Effect: tr("Windows Update, Defender y la Store siguen funcionando."), Safe: true, Button: tr("Activar"), Prot: "win", Bytes: max(diag, ms) + 1<<40})
	}
	type group struct {
		owner, cat string
		apps       []string
		doms       []string
		n          uint64
		effect     string
	}
	gs := map[string]*group{}
	var known []string
	for d, b := range doms {
		if _, bad := lookup(neverAdvise, d); bad || isMicrosoft(d) || e.domBlocked(d) {
			continue
		}
		if contains(hostsTrackers, d) {
			known = append(known, d)
		}
		c, o := classify(d)
		if c == "" {
			continue
		}
		g := gs[o+c]
		if g == nil {
			g = &group{owner: o, cat: c}
			gs[o+c] = g
		}
		g.doms = append(g.doms, d)
		g.n += b
		if x, ok := lookup(sideEffects, d); ok {
			g.effect = x
		}
		for _, a := range e.st.DomApps[d] {
			if !contains(g.apps, a) {
				g.apps = append(g.apps, a)
			}
		}
	}
	if !e.st.Trackers && len(known) >= 3 {
		sort.Strings(known)
		add(advice{ID: "prot:trackers", Title: tr("Bloquear los rastreadores conocidos"), Why: trf("Esta semana se han usado %d de los %d dominios de la lista, como %s.", len(known), len(hostsTrackers), list(known, 2)),
			Effect: tr("Alguna web puede pedirte que desactives el bloqueador."), Safe: true, Button: tr("Activar"), Prot: "trackers", Bytes: 1 << 39})
	}
	for k, g := range gs {
		sort.Strings(g.apps)
		sort.Strings(g.doms)
		who := tr("Alguna aplicación")
		if len(g.apps) > 0 {
			l := make([]string, len(g.apps))
			for i, a := range g.apps {
				l[i] = shown(a)
			}
			who = list(l, 2)
		}
		what := map[string]string{"tele": tr("datos de uso y errores"), "ana": tr("datos de seguimiento"), "ads": tr("datos para publicidad")}[g.cat]
		why := trf("%s envía %s a %s", who, what, g.owner)
		if len(g.apps) > 1 {
			why = trf("%s envían %s a %s", who, what, g.owner)
		} else if len(g.apps) == 1 && g.apps[0] == g.owner {
			why = trf("%s envía %s a sus propios servidores", who, what)
		}
		if g.n > 0 {
			why = trf("%s: %s esta semana", why, size(g.n))
		}
		a := advice{ID: "dom:" + k, Title: map[string]string{"tele": trf("Bloquear la telemetría de %s", g.owner), "ana": trf("Bloquear el seguimiento de %s", g.owner), "ads": trf("Bloquear la publicidad de %s", g.owner)}[g.cat],
			what: map[string]string{"tele": "la telemetría de ", "ana": "el seguimiento de ", "ads": "la publicidad de "}[g.cat] + g.owner,
			Why:  why + ".", Effect: tr(g.effect), Safe: g.effect == "", Button: tr("Bloquear"), Doms: g.doms, Bytes: g.n}
		if a.Effect == "" {
			a.Effect = tr("No se conocen efectos visibles.")
			if g.cat == "ads" {
				a.Effect = tr("Alguna web puede pedirte que desactives el bloqueador.")
			}
		}
		add(a)
	}
	// Navegadores que resuelven por su cuenta: sus dominios ni se ven ni se bloquean.
	if !on("dns") {
		var br []string
		for _, a := range e.apps {
			if !isBrowser(a.Name) || a.Down < 500000 {
				continue
			}
			seen := false
			for _, d := range e.doms {
				seen = seen || contains(d.Apps, a.Name)
			}
			if !seen && !contains(br, a.Name) {
				br = append(br, a.Name)
			}
		}
		if len(br) > 0 {
			sort.Strings(br)
			why := trf("%s se salta el DNS de Windows, así que los bloqueos de dominios no funcionan en él.", br[0])
			if len(br) > 1 {
				why = trf("%s se saltan el DNS de Windows, así que los bloqueos de dominios no funcionan en ellos.", list(br, 3))
			}
			add(advice{ID: "prot:dns", Title: tr("Aplicar los bloqueos también al navegador"), Why: why,
				Effect: tr("Tu operadora podrá ver qué dominios visitas, salvo que cifres el DNS en Windows."), Button: tr("Activar"), Prot: "dns", Bytes: 1 << 38})
		}
	}
	if on("win") {
		for _, p := range [][3]string{
			{"tasks", tr("Desactivar las tareas de diagnóstico"), tr("Preparan en segundo plano los datos que Windows envía.")},
			{"ads", tr("Apagar la publicidad personalizada"), tr("Windows usa un identificador tuyo para personalizar anuncios y sugerencias.")}} {
			if !on(p[0]) {
				add(advice{ID: "prot:" + p[0], Title: p[1], Why: p[2], Effect: tr("No se conocen efectos visibles."), Safe: true, Button: tr("Activar"), Prot: p[0]})
			}
		}
	}
	sort.Slice(l, func(i, j int) bool {
		if l[i].Bytes != l[j].Bytes {
			return l[i].Bytes > l[j].Bytes
		}
		return l[i].ID < l[j].ID
	})
	return l
}

// follow aplica una recomendación.
func (e *Engine) follow(id string) error {
	for _, a := range e.advise() {
		if a.ID != id {
			continue
		}
		if a.Prot != "" {
			return e.Protect(a.Prot, true)
		}
		return e.blockDomains(a.Doms, a.what)
	}
	return errT("esa recomendación ya no está disponible")
}

// blockDomains bloquea varios dominios con una sola escritura del archivo hosts.
func (e *Engine) blockDomains(ds []string, what string) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	e.mu.Lock()
	defer e.mu.Unlock()
	var newB, newA []string
	for _, d := range ds {
		if !domRe.MatchString(d) || isMicrosoft(d) {
			continue
		}
		if e.st.AllowDoms[d] {
			delete(e.st.AllowDoms, d)
			newA = append(newA, d)
		}
		if !e.domBlocked(d) {
			e.st.BlockDoms[d] = true
			newB = append(newB, d)
		}
	}
	if err := e.writeHosts(); err != nil {
		for _, d := range newB {
			delete(e.st.BlockDoms, d)
		}
		for _, d := range newA {
			e.st.AllowDoms[d] = true
		}
		return err
	}
	e.event("block", "Has bloqueado "+what, "")
	return e.save()
}

// followAll aplica las recomendaciones sin efectos conocidos, incluidas las que aparecen al activar otras.
func (e *Engine) followAll() error {
	var errs []string
	tried := map[string]bool{}
	for again := true; again; {
		again = false
		for _, a := range e.advise() {
			if a.Safe && !tried[a.ID] {
				tried[a.ID], again = true, true
				if err := e.follow(a.ID); err != nil {
					errs = append(errs, err.Error())
				}
				break // la lista cambia al aplicar cada una
			}
		}
	}
	return join(errs)
}

func join(errs []string) error {
	if len(errs) == 0 {
		return nil
	}
	return errT("parte de los cambios ha fallado: %s", strings.Join(errs, "; "))
}
