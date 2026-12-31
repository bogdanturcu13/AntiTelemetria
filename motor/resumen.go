package main

import (
	"fmt"
	"net/netip"
	"sort"
	"strconv"
	"strings"
	"time"
)

// Lo que enseña Inicio (hoy, quién te rastrea, novedades), los sitios nuevos, el detalle
// de cada país, la comparación con el periodo anterior y los permisos de 10 minutos.

func dayNum(t time.Time) int32 {
	_, z := t.Zone()
	return int32((t.Unix() + int64(z)) / 86400)
}

func (e *Engine) today(now time.Time) (s Sum) {
	for h := 0; h < 24; h++ {
		s.add(e.st.Hours[fmt.Sprintf("%sT%02d", now.Format("2006-01-02"), h)])
	}
	return
}

func (s *Sum) add(x *Sum) {
	if x != nil {
		s.Down += x.Down
		s.Up += x.Up
		s.Trk += x.Trk
		s.Cut += x.Cut
	}
}

// ---------- Novedades ----------

func (v Event) text() string {
	if v.Dom == "" {
		return v.Text
	}
	if v.N == 1 {
		return v.Dom + " bloqueado"
	}
	return fmt.Sprintf("%s bloqueado %d veces", v.Dom, v.N)
}

// cutEvent apunta un intento bloqueado: una sola línea por dominio y día.
func (e *Engine) cutEvent(d string) {
	now := time.Now()
	for i := len(e.events) - 1; i >= 0; i-- {
		if v := &e.events[i]; v.Dom == d && dayNum(time.UnixMilli(v.T)) == dayNum(now) {
			v.N++
			return
		}
	}
	e.event("cut", "", "")
	v := &e.events[len(e.events)-1]
	v.Dom, v.N = d, 1
}

func when(now, t time.Time) string {
	switch dayNum(now) - dayNum(t) {
	case 0:
		return t.Format("15:04")
	case 1:
		return "ayer"
	}
	return fmt.Sprintf("%d %s", t.Day(), mo[t.Month()-1])
}

// ---------- Quién te rastrea ----------

type ownerRow struct {
	N       string   `json:"n"`
	V       uint64   `json:"v"`
	Doms    []string `json:"doms"`
	Blocked bool     `json:"blocked"`
	Effect  string   `json:"effect"`
}

// ownerDoms junta los rastreadores vistos esta semana por empresa.
func (e *Engine) ownerDoms(now time.Time) map[string]*ownerRow {
	m := map[string]*ownerRow{}
	see := func(d string, v uint64) {
		c, o := classify(d)
		if c == "" || o == "" {
			return
		}
		r := m[o]
		if r == nil {
			r = &ownerRow{N: o, Doms: []string{}}
			m[o] = r
		}
		r.V += v
		if !contains(r.Doms, d) {
			r.Doms = append(r.Doms, d)
		}
	}
	for i := 0; i < 7; i++ {
		for d, s := range e.st.DayTrk[now.AddDate(0, 0, -i).Format("2006-01-02")] {
			see(d, s.Trk)
		}
	}
	for d := range e.doms {
		see(d, 0)
	}
	return m
}

func canBlock(d string) bool {
	_, never := lookup(neverAdvise, d)
	return !never && !isMicrosoft(d)
}

func (e *Engine) owners(now time.Time) []ownerRow {
	l := []ownerRow{}
	for _, r := range e.ownerDoms(now) {
		if r.V == 0 {
			continue
		}
		sort.Strings(r.Doms)
		// Los dominios de Microsoft no se pueden bloquear en hosts: se corta con su protección.
		r.Blocked = true
		any := false
		for _, d := range r.Doms {
			if canBlock(d) {
				any = true
				r.Blocked = r.Blocked && e.domBlocked(d)
				if x, ok := lookup(sideEffects, d); ok {
					r.Effect = x
				}
			}
		}
		if r.N == "Microsoft" {
			_, on := e.st.Protect["win"]
			r.Blocked = r.Blocked && on
		} else if !any {
			continue
		}
		l = append(l, *r)
	}
	sort.Slice(l, func(i, j int) bool { return l[i].V > l[j].V || l[i].V == l[j].V && l[i].N < l[j].N })
	return l[:min(5, len(l))]
}

func (e *Engine) blockOwner(o string, on bool) error {
	e.mu.Lock()
	r := e.ownerDoms(time.Now())[o]
	var doms, blocked []string
	if r != nil {
		for _, d := range r.Doms {
			if canBlock(d) {
				doms = append(doms, d)
				if e.domBlocked(d) {
					blocked = append(blocked, d)
				}
			}
		}
	}
	e.mu.Unlock()
	if r == nil {
		return fmt.Errorf("no se han visto rastreadores de %s esta semana", o)
	}
	var errs []string
	if o == "Microsoft" {
		if err := e.Protect("win", on); err != nil {
			errs = append(errs, err.Error())
		}
	}
	if on && len(doms) > 0 {
		if err := e.blockDomains(doms, "Bloquear a "+o); err != nil {
			errs = append(errs, err.Error())
		}
	}
	if on && len(errs) == 0 {
		e.say("Rastreadores de " + o + " bloqueados")
	}
	if !on {
		for _, d := range blocked {
			if err := e.BlockDomain(d, false); err != nil {
				errs = append(errs, err.Error())
			}
		}
	}
	return join(errs)
}

// ---------- Sitios nuevos ----------

// site reduce un dominio a su sitio: rr4.googlevideo.com y rr7.googlevideo.com son el mismo.
func site(d string) string {
	p := strings.Split(d, ".")
	n := 2
	if l := len(p); l > 2 && len(p[l-1]) == 2 && contains([]string{"co", "com", "org", "net", "gob", "gov", "edu", "ac"}, p[l-2]) {
		n = 3
	}
	return strings.Join(p[max(0, len(p)-n):], ".")
}

// markNew apunta el sitio la primera vez que se le pone nombre. Los navegadores no cuentan:
// cada página que visitas sería una novedad.
func (e *Engine) markNew(f *Flow, a *App, now time.Time) {
	if f.key != "" || f.Dom == "" || f.PTR || f.Cat == "lan" || isBrowser(a.Name) {
		return
	}
	f.key = a.Name + "|" + site(f.Dom)
	today := dayNum(now)
	v, ok := e.st.Dst[f.key]
	if !ok {
		if len(e.st.Dst) > 10000 {
			return
		}
		v[0] = today
	}
	v[1] = today
	e.st.Dst[f.key] = v
	f.New = v[0] == today && e.st.Since < today // el primer día todo sería nuevo
}

func (e *Engine) prune(now time.Time) {
	today := dayNum(now)
	for k, v := range e.st.Dst {
		if today-v[1] > 90 {
			delete(e.st.Dst, k)
		}
	}
	lim := now.AddDate(0, 0, -31).Format("2006-01-02")
	for day, m := range e.st.DayDst {
		if day < lim {
			delete(e.st.DayDst, day)
		} else if len(m) > 300 {
			l := make([]string, 0, len(m))
			for k := range m {
				l = append(l, k)
			}
			sort.Slice(l, func(i, j int) bool { return m[l[i]].Down+m[l[i]].Up > m[l[j]].Down+m[l[j]].Up })
			for _, k := range l[200:] {
				delete(m, k)
			}
		}
	}
}

// ---------- Detalle de un país ----------

type dstRow struct {
	App     string `json:"app"`
	Dom     string `json:"dom"`
	Kind    string `json:"kind"`
	V       uint64 `json:"v"`
	Trk     uint64 `json:"trk"`
	Blocked bool   `json:"blocked"`
}

func (e *Engine) country(geo, days int) []dstRow {
	e.mu.Lock()
	defer e.mu.Unlock()
	m := map[string]*Sum{}
	for i := 0; i < max(1, days); i++ {
		for k, s := range e.st.DayDst[time.Now().AddDate(0, 0, -i).Format("2006-01-02")] {
			if g, rest, _ := strings.Cut(k, "|"); g == strconv.Itoa(geo) {
				if m[rest] == nil {
					m[rest] = &Sum{}
				}
				m[rest].add(s)
			}
		}
	}
	l := []dstRow{}
	for k, s := range m {
		i := strings.LastIndexByte(k, '|')
		r := dstRow{App: k[:i], Dom: k[i+1:], Kind: "domain", V: s.Down + s.Up, Trk: s.Trk}
		if _, err := netip.ParseAddr(r.Dom); err == nil {
			r.Kind, r.Blocked = "ip", e.st.BlockIPs[r.Dom]
		} else {
			r.Blocked = e.domBlocked(r.Dom)
		}
		l = append(l, r)
	}
	sort.Slice(l, func(i, j int) bool {
		if l[i].V != l[j].V {
			return l[i].V > l[j].V
		}
		return l[i].App+l[i].Dom < l[j].App+l[j].Dom
	})
	return l[:min(60, len(l))]
}

// ---------- Comparación con el periodo anterior ----------

// compare suma el periodo actual y el anterior hasta la misma hora, para que un día a medias
// no parezca una bajada. ok es falso si aún no hay datos de todo el periodo anterior.
func (e *Engine) compare(now time.Time, days int) (cur, prev Sum, ok bool) {
	n := days*24 - 24 + now.Hour() + 1
	if days <= 1 {
		n, days = 24, 1
	}
	key := func(back, h int) string {
		return time.Date(now.Year(), now.Month(), now.Day()-back, now.Hour()-h, 0, 0, 0, now.Location()).Format("2006-01-02T15")
	}
	for h := 0; h < n; h++ {
		cur.add(e.st.Hours[key(0, h)])
		prev.add(e.st.Hours[key(days, h)])
	}
	start := key(days, n-1)
	for k := range e.st.Hours {
		if k <= start {
			return cur, prev, true
		}
	}
	return cur, prev, false
}

// ---------- Permitir durante un rato ----------

type temp struct {
	Name  string `json:"name"`
	Until int64  `json:"until"`
}

type tempRow struct {
	Kind  string `json:"kind"`
	Value string `json:"value"`
	Name  string `json:"name"`
	Left  int    `json:"left"` // minutos
}

func (e *Engine) block(kind, v string, on bool) error {
	switch kind {
	case "app":
		return e.BlockApp(v, on)
	case "ip":
		return e.BlockIP(v, on)
	case "domain":
		return e.BlockDomain(v, on)
	}
	return fmt.Errorf("petición desconocida")
}

func (e *Engine) allowFor(kind, v string, d time.Duration) error {
	k := kind + "|" + v
	e.mu.Lock()
	name, on := v, false
	switch kind {
	case "app":
		name, on = e.st.BlockApps[v]
	case "ip":
		on = e.st.BlockIPs[v]
	case "domain":
		on = e.domBlocked(v)
	}
	if on {
		// Se apunta antes de permitir: si algo falla a medias, se vuelve a bloquear igualmente.
		e.st.Temp[k] = temp{name, time.Now().Add(d).UnixMilli()}
	}
	e.mu.Unlock()
	if !on {
		return fmt.Errorf("%s no está bloqueado", v)
	}
	if err := e.block(kind, v, false); err != nil {
		e.dropTemp(kind, v)
		return err
	}
	e.say(fmt.Sprintf("%s desbloqueado durante %d minutos", name, int(d.Minutes())))
	return nil
}

// say cambia el texto de la última novedad.
func (e *Engine) say(t string) {
	e.mu.Lock()
	defer e.mu.Unlock()
	if n := len(e.events); n > 0 {
		e.events[n-1].Text = t
	}
}

func (e *Engine) dropTemp(kind, v string) {
	e.mu.Lock()
	defer e.mu.Unlock()
	delete(e.st.Temp, kind+"|"+v)
}

// endTemps vuelve a bloquear lo que ya ha cumplido su tiempo, o todo al cerrar el programa.
func (e *Engine) endTemps(all bool) {
	e.mu.Lock()
	now := time.Now().UnixMilli()
	due := map[string]temp{}
	for k, t := range e.st.Temp {
		if all || t.Until <= now {
			due[k] = t
			e.st.Temp[k] = temp{t.Name, now + 60000} // si falla, se reintenta en un minuto
			if kind, v, _ := strings.Cut(k, "|"); kind == "app" && e.apps[v] == nil {
				e.st.BlockApps[v] = t.Name // puede que aún no se haya vuelto a abrir
			}
		}
	}
	e.mu.Unlock()
	for k, t := range due {
		kind, v, _ := strings.Cut(k, "|")
		if err := e.block(kind, v, true); err == nil {
			e.dropTemp(kind, v)
			e.say(t.Name + " se ha vuelto a bloquear")
		}
	}
	if len(due) > 0 && !e.demo {
		e.mu.Lock()
		e.save()
		e.mu.Unlock()
	}
}
