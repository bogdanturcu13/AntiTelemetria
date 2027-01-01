package main

/*
#include <stdlib.h>
*/
import "C"

import (
	"encoding/csv"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime/debug"
	"sort"
	"strings"
	"sync"
	"time"
	"unsafe"
)

// La ventana (Rust) y el motor (Go) van en el mismo proceso y se hablan con estas
// funciones: no hay servidor web ni puertos abiertos.

var (
	eng     *Engine
	lastEvt int64
	iconMu  sync.Mutex
	icons   = map[string]*rgba{}
)

type rgba struct {
	W   int    `json:"w"`
	H   int    `json:"h"`
	Pix []byte `json:"pix"`
}

func main() {}

//export at_start
func at_start(demo C.int) *C.char {
	debug.SetGCPercent(40)
	debug.SetMemoryLimit(48 << 20)
	setLang("")
	dir := dataDir()
	if demo != 0 {
		dir = filepath.Join(os.TempDir(), "Chivato-demo")
		os.RemoveAll(dir)
	} else {
		if !isAdmin() {
			return C.CString(tr("Hacen falta permisos de administrador para ver el tráfico de todas las aplicaciones."))
		}
		if alreadyRunning() {
			return C.CString("YA")
		}
		closeOld()
		if err := moveData(dir, oldDataDir()); err != nil {
			return C.CString(err.Error())
		}
	}
	e, err := newEngine(dir)
	if err != nil {
		return C.CString(trf("No se puede abrir la configuración: %s", err))
	}
	e.demo = demo != 0
	if !e.demo {
		e.rename()
	}
	eng = e
	if e.demo {
		go e.runDemo()
	} else {
		fwAll(ruleName("corte", "todo"), false) // por si se cerró de golpe con internet cortado
		startCapture(e)
	}
	e.run()
	if !e.demo {
		go e.watch()
		go e.refreshAutostart()
		go e.updates()
	}
	return C.CString("")
}

//export at_wait_show
func at_wait_show() { waitShow() }

//export at_wait_notice
func at_wait_notice() *C.char {
	b, _ := json.Marshal(eng.nextNotice())
	return C.CString(string(b))
}

//export at_stop
func at_stop() *C.char {
	if eng == nil {
		return C.CString("")
	}
	msg := ""
	eng.endTemps(true)
	if eng.cut {
		if err := eng.Cut(false); err != nil {
			msg = trf("No se ha podido restablecer la conexión: %s\nBorra la regla «Chivato corte: todo» del Firewall de Windows.", err)
		}
	}
	if !eng.demo {
		eng.mu.Lock()
		eng.save()
		eng.mu.Unlock()
		stopTrace()
	}
	return C.CString(msg)
}

//export at_free
func at_free(p *C.char) { C.free(unsafe.Pointer(p)) }

//export at_call
func at_call(name, body *C.char) *C.char {
	var b req
	if s := C.GoString(body); s != "" {
		if err := json.Unmarshal([]byte(s), &b); err != nil {
			return C.CString(`{"error":"petición no válida"}`)
		}
	}
	v, err := api(C.GoString(name), b)
	if err != nil {
		v = map[string]string{"error": err.Error()}
	} else if v == nil {
		v = map[string]bool{"ok": true}
	}
	out, _ := json.Marshal(v)
	return C.CString(string(out))
}

type req struct {
	Kind, Value, ID, URL, User, Pass, Client string
	On                                       bool
	Days, N                                  int
}

func api(name string, b req) (any, error) {
	e := eng
	switch name {
	case "snap":
		return e.snap(), nil
	case "hist":
		e.mu.Lock()
		defer e.mu.Unlock()
		return append([][4]uint64{}, e.hist...), nil
	case "flows":
		return e.flowList(1500), nil
	case "domains":
		return e.domainList(), nil
	case "week":
		return e.week(), nil
	case "history":
		return e.history(b.Days), nil
	case "protect":
		return e.protection(), nil
	case "icon":
		return e.icon(b.ID), nil
	case "export":
		return e.export()
	case "home":
		return e.homeData()
	case "lan":
		return e.lanScan()
	case "country":
		return e.country(b.N, b.Days), nil
	case "allowfor":
		return nil, e.allowFor(b.Kind, b.Value, 10*time.Minute)
	case "blockowner":
		return nil, e.blockOwner(b.Value, b.On)
	case "block":
		e.dropTemp(b.Kind, b.Value)
		switch b.Kind {
		case "app":
			return nil, e.BlockApp(b.Value, b.On)
		case "domain":
			return nil, e.BlockDomain(b.Value, b.On)
		case "ip":
			return nil, e.BlockIP(b.Value, b.On)
		}
	case "setprotect":
		return nil, e.Protect(b.ID, b.On)
	case "cut":
		return nil, e.Cut(b.On)
	case "pause":
		e.mu.Lock()
		e.paused = b.On
		e.mu.Unlock()
		return nil, nil
	case "geo":
		return e.geo(b.Days), nil
	case "advice":
		l := e.advise()
		e.mu.Lock()
		e.tips = len(l)
		e.mu.Unlock()
		return l, nil
	case "follow":
		return nil, e.follow(b.ID)
	case "followall":
		return nil, e.followAll()
	case "ignore":
		e.mu.Lock()
		defer e.mu.Unlock()
		set(e.st.Ignored, b.ID, b.On)
		return nil, e.save()
	case "unignore":
		e.mu.Lock()
		defer e.mu.Unlock()
		e.st.Ignored = map[string]bool{}
		return nil, e.save()
	case "check":
		if len(e.check(false)) == 0 {
			return map[string]string{"text": tr("Todas las protecciones siguen activas.")}, nil
		}
		return map[string]string{"text": tr("Hay protecciones desactivadas. Puedes activarlas desde el aviso de arriba.")}, nil
	case "repair":
		return nil, e.repair()
	case "revert":
		return map[string]any{"errors": strings.Join(e.RevertAll(), "; ")}, nil
	case "setting":
		if b.ID == "autostart" {
			if err := e.sys(func() error { return setAutostart(b.On) }); err != nil {
				return nil, err
			}
		}
		e.mu.Lock()
		defer e.mu.Unlock()
		switch b.ID {
		case "autostart":
			e.st.Autostart, e.st.AutoVer = b.On, version
		case "lang":
			e.st.Lang = b.Value
			setLang(b.Value)
		case "background":
			e.st.CloseQuits = !b.On
		case "autofix":
			e.st.AutoFix = b.On
		case "notify":
			e.st.NoNotify = !b.On
		case "updates":
			e.st.NoUpdates = !b.On
			if !b.On {
				e.latest = ""
			}
		}
		return nil, e.save()
	case "closed":
		// La ventana se ha cerrado y el programa sigue: se explica solo la primera vez.
		e.mu.Lock()
		defer e.mu.Unlock()
		if e.st.CloseTold {
			return map[string]string{}, nil
		}
		e.st.CloseTold = true
		return map[string]string{"text": tr("La ventana se ha cerrado, pero sigue vigilando. Está en el icono junto al reloj (o en la flecha ^). Para cerrarla del todo: botón derecho > Cerrar programa.")}, e.save()
	case "update":
		if e.demo {
			return map[string]string{"text": tr("La demostración no busca actualizaciones.")}, nil
		}
		if err := e.checkUpdate(); err != nil {
			return nil, err
		}
		e.mu.Lock()
		defer e.mu.Unlock()
		if e.latest == "" {
			return map[string]string{"text": tr("Tienes la última versión.")}, nil
		}
		return map[string]string{"text": trf("Hay una versión nueva: la %s.", e.latest)}, nil
	case "getupdate":
		return nil, e.openUpdate()
	case "homeconnect":
		return nil, e.homeConnect(b.URL, b.User, b.Pass)
	case "homeforget":
		return nil, e.homeForget()
	case "homeblock":
		return nil, e.homeBlock(b.Client, b.Value, b.On)
	}
	return nil, errT("petición desconocida")
}

type cutRow struct {
	Dom   string   `json:"dom"`
	Owner string   `json:"owner"`
	Apps  []string `json:"apps"`
}
type evRow struct {
	H    string `json:"h"`
	Text string `json:"text"`
}

func (e *Engine) snap() any {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := time.Now()
	ms := now.UnixMilli()
	apps := make([]App, 0, len(e.apps))
	quiet := e.quietApps()
	for _, a := range e.apps {
		a.Quiet = quiet[a.ID]
		c := *a
		c.Name = shown(a.Name)
		apps = append(apps, c)
	}
	fl := []Flow{}
	for _, f := range e.flows {
		if ms-f.Last < 10000 && f.Down+f.Up > 0 {
			fl = append(fl, *f)
		}
	}
	sort.Slice(fl, func(i, j int) bool { return fl[i].RD+fl[i].RU > fl[j].RD+fl[j].RU })
	if len(fl) > 300 {
		fl = fl[:300]
	}
	cuts := []cutRow{}
	for _, d := range e.doms {
		if d.Cut > 0 && ms-d.Last < 10000 && len(cuts) < 60 && e.domBlocked(d.Dom) {
			cuts = append(cuts, cutRow{d.Dom, d.Owner, append([]string{}, d.Apps...)})
		}
	}
	evs := []evRow{}
	for i := len(e.events) - 1; i >= 0 && len(evs) < 60; i-- {
		evs = append(evs, evRow{when(now, time.UnixMilli(e.events[i].T)), e.events[i].text()})
	}
	_, tz := now.Zone()
	return map[string]any{"t": ms, "tz": tz, "rd": e.rd, "ru": e.ru, "rt": e.rt, "ncut": e.total.Cut, "apps": apps, "flows": fl, "cuts": cuts,
		"events": evs, "paused": e.paused, "cut": e.cut, "err": e.capErr, "demo": e.demo, "background": !e.st.CloseQuits,
		"drift": e.shownDrift(), "tips": e.tips, "update": e.latest, "version": version, "english": english.Load(), "today": e.today(now)}
}

// quietApps da las aplicaciones cuyos rastreadores vistos están todos bloqueados.
func (e *Engine) quietApps() map[string]bool {
	_, win := e.st.Protect["win"]
	q := map[string]bool{}
	for _, f := range e.flows {
		if f.Cat != "tele" && f.Cat != "ads" && f.Cat != "ana" {
			continue
		}
		cut := e.domBlocked(f.Dom) || e.st.BlockIPs[f.IP] || win && strings.HasSuffix(f.App, "|DiagTrack")
		if v, ok := q[f.App]; !ok || v {
			q[f.App] = cut
		}
	}
	return q
}

func (e *Engine) flowList(max int) []Flow {
	e.mu.Lock()
	defer e.mu.Unlock()
	l := make([]Flow, 0, len(e.flows))
	for _, f := range e.flows {
		l = append(l, *f)
	}
	sort.Slice(l, func(i, j int) bool { return l[i].Last > l[j].Last })
	if len(l) > max {
		l = l[:max]
	}
	return l
}

func (e *Engine) domainList() []Domain {
	e.mu.Lock()
	defer e.mu.Unlock()
	l := make([]Domain, 0, len(e.doms))
	for _, d := range e.doms {
		c := *d
		c.Blocked = e.domBlocked(d.Dom)
		c.Apps = append([]string{}, d.Apps...)
		l = append(l, c)
	}
	sort.Slice(l, func(i, j int) bool { return l[i].Last > l[j].Last })
	if len(l) > 1500 {
		l = l[:1500]
	}
	return l
}

type pair struct {
	N string `json:"n"`
	V uint64 `json:"v"`
}

func top(m map[string]uint64, max int, rest string) []pair {
	l := []pair{}
	for k, v := range m {
		if v > 0 {
			l = append(l, pair{shown(k), v})
		}
	}
	sort.Slice(l, func(i, j int) bool { return l[i].V > l[j].V || l[i].V == l[j].V && l[i].N < l[j].N })
	if len(l) > max {
		r := uint64(0)
		for _, p := range l[max:] {
			r += p.V
		}
		l = l[:max]
		if rest != "" {
			l = append(l, pair{rest, r})
		}
	}
	return l
}

var (
	wd   = []string{"dom", "lun", "mar", "mié", "jue", "vie", "sáb"}
	wdEN = []string{"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"}
	mo   = []string{"ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"}
)

// dayMonth da un día corto: «5 ene» o «Jan 5».
func dayMonth(t time.Time) string {
	if english.Load() {
		return t.Format("Jan 2")
	}
	return fmt.Sprintf("%d %s", t.Day(), mo[t.Month()-1])
}

func weekday(t time.Time) string {
	if english.Load() {
		return wdEN[t.Weekday()]
	}
	return wd[t.Weekday()]
}

func (e *Engine) week() any {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := time.Now()
	days, cells, own := []string{}, []uint64{}, map[string]uint64{}
	for i := 6; i >= 0; i-- {
		d := now.AddDate(0, 0, -i)
		k := d.Format("2006-01-02")
		n := tr("hoy")
		if i > 0 {
			n = fmt.Sprintf("%s %d", weekday(d), d.Day())
		}
		days = append(days, n)
		for h := 0; h < 24; h++ {
			v := uint64(0)
			if s := e.st.Hours[fmt.Sprintf("%sT%02d", k, h)]; s != nil {
				v = s.Trk
			}
			cells = append(cells, v)
		}
		for dom, s := range e.st.DayTrk[k] {
			o := dom
			if _, w := classify(dom); w != "" {
				o = w
			}
			own[o] += s.Trk
		}
	}
	return map[string]any{"days": days, "cells": cells, "owners": top(own, 8, tr("Otras")), "trackers": e.owners(now)}
}

type bar struct {
	L string `json:"l"`
	Sum
}

func (e *Engine) history(days int) any {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := time.Now()
	bars := []bar{}
	if days <= 1 {
		for i := 23; i >= 0; i-- {
			t := now.Add(-time.Duration(i) * time.Hour)
			b := bar{L: t.Format("15:00")}
			if s := e.st.Hours[t.Format("2006-01-02T15")]; s != nil {
				b.Sum = *s
			}
			bars = append(bars, b)
		}
		days = 1
	} else {
		for i := days - 1; i >= 0; i-- {
			t := now.AddDate(0, 0, -i)
			b := bar{L: dayMonth(t)}
			for h := 0; h < 24; h++ {
				if s := e.st.Hours[fmt.Sprintf("%sT%02d", t.Format("2006-01-02"), h)]; s != nil {
					b.Down += s.Down
					b.Up += s.Up
					b.Trk += s.Trk
					b.Cut += s.Cut
				}
			}
			bars = append(bars, b)
		}
	}
	apps, trk := map[string]uint64{}, map[string]uint64{}
	for i := 0; i < days; i++ {
		k := now.AddDate(0, 0, -i).Format("2006-01-02")
		for n, s := range e.st.DayApps[k] {
			apps[n] += s.Down + s.Up
		}
		for n, s := range e.st.DayTrk[k] {
			trk[n] += s.Trk
		}
	}
	cur, prev, ok := e.compare(now, days)
	return map[string]any{"bars": bars, "apps": top(apps, 8, ""), "trk": top(trk, 8, ""), "cur": cur, "prev": prev, "cmp": ok}
}

func (e *Engine) protection() any {
	l := protectList()
	e.mu.Lock()
	defer e.mu.Unlock()
	for i := range l {
		_, l[i].On = e.st.Protect[l[i].ID]
		l[i].Title, l[i].Desc, l[i].Note = tr(l[i].Title), tr(l[i].Desc), tr(l[i].Note)
	}
	l = append([]ProtInfo{{ID: "trackers", Title: tr("Rastreadores conocidos"), On: e.st.Trackers,
		Desc:    trf("Bloquea %d dominios de analítica, publicidad y telemetría para todas las aplicaciones, mediante el archivo hosts.", len(hostsTrackers)),
		Note:    tr("Algunas webs pueden pedirte que desactives el bloqueador. Puedes permitir un dominio suelto desde Bloqueos."),
		Details: hostsTrackers}}, l...)
	keys := func(m map[string]bool) []string {
		l := []string{}
		for k := range m {
			l = append(l, k)
		}
		sort.Strings(l)
		return l
	}
	apps := map[string]string{}
	for k, v := range e.st.BlockApps {
		apps[k] = shown(v)
	}
	temps := []tempRow{}
	for k, t := range e.st.Temp {
		kind, v, _ := strings.Cut(k, "|")
		temps = append(temps, tempRow{kind, v, shown(t.Name), max(1, int((t.Until-time.Now().UnixMilli()+59999)/60000))})
	}
	sort.Slice(temps, func(i, j int) bool { return temps[i].Name < temps[j].Name })
	return map[string]any{"items": l, "temps": temps, "apps": apps, "doms": keys(e.st.BlockDoms), "ips": keys(e.st.BlockIPs), "allow": keys(e.st.AllowDoms),
		"background": !e.st.CloseQuits, "autostart": e.st.Autostart, "old": oldBackup(),
		"autofix": e.st.AutoFix, "notify": !e.st.NoNotify, "updates": !e.st.NoUpdates, "checked": e.checked, "ignored": len(e.st.Ignored), "lang": e.st.Lang}
}

func (e *Engine) icon(id string) *rgba {
	iconMu.Lock()
	defer iconMu.Unlock()
	i, ok := icons[id]
	if !ok && id != "" {
		if i = appIcon(id); i != nil {
			icons[id] = i
		}
	}
	if i == nil {
		return &rgba{Pix: []byte{}}
	}
	return i
}

func (e *Engine) export() (any, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return nil, err
	}
	dir := filepath.Join(home, "Downloads")
	if _, err := os.Stat(dir); err != nil {
		dir = home
	}
	p := filepath.Join(dir, "Chivato "+time.Now().Format("2006-01-02 15.04.05")+".csv")
	f, err := os.OpenFile(p, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0644)
	if err != nil {
		return nil, errT("no se puede guardar el archivo: %w", err)
	}
	defer f.Close()
	f.WriteString("\xef\xbb\xbf")
	c := csv.NewWriter(f)
	c.Comma = ';'
	c.Write([]string{tr("Aplicación"), tr("Destino"), "IP", tr("Puerto"), tr("Protocolo"), tr("Tipo"), tr("Empresa"), tr("Bajada (bytes)"), tr("Subida (bytes)"), tr("Primera vez"), tr("Última vez")})
	for _, f := range e.flowList(100000) {
		ts := func(ms int64) string { return time.UnixMilli(ms).Format("2006-01-02 15:04:05") }
		cat := map[string]string{"": "Normal", "tele": tr("Telemetría"), "ads": tr("Publicidad"), "ana": tr("Analítica"), "lan": tr("Red local")}[f.Cat]
		dom := f.Dom
		if dom != "" && strings.ContainsAny(dom[:1], "=+-@") {
			dom = "'" + dom
		}
		c.Write([]string{f.App, dom, f.IP, fmt.Sprint(f.Port), f.Proto, cat, f.Owner, fmt.Sprint(f.Down), fmt.Sprint(f.Up), ts(f.First), ts(f.Last)})
	}
	c.Flush()
	if err := c.Error(); err != nil {
		return nil, err
	}
	return map[string]string{"path": p}, nil
}
