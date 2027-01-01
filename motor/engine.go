package main

import (
	"context"
	"encoding/json"
	"fmt"
	"net"
	"net/netip"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"
)

type App struct {
	ID      string `json:"id"` // ruta, o ruta|servicio en svchost
	Name    string `json:"name"`
	Path    string `json:"path"`
	Svc     string `json:"svc,omitempty"`
	Down    uint64 `json:"down"`
	Up      uint64 `json:"up"`
	Trk     uint64 `json:"trk"`
	Quiet   bool   `json:"quiet"` // rastreaba, pero ya se le han bloqueado todos los rastreadores
	RD      uint64 `json:"rd"`
	RU      uint64 `json:"ru"`
	Conns   int    `json:"conns"`
	Blocked bool   `json:"blocked"`
	First   int64  `json:"first"`
	Last    int64  `json:"last"`
}

type flowKey struct {
	app, proto string
	ip         netip.Addr
	port       uint16
}

type Flow struct {
	App   string `json:"app"`
	Dom   string `json:"dom"`
	PTR   bool   `json:"ptr,omitempty"` // nombre deducido por DNS inverso
	IP    string `json:"ip"`
	Port  uint16 `json:"port"`
	Proto string `json:"proto"`
	Cat   string `json:"cat"` // "", tele, ads, ana, lan
	Owner string `json:"owner,omitempty"`
	RD    uint64 `json:"rd"`
	RU    uint64 `json:"ru"`
	Down  uint64 `json:"down"`
	Up    uint64 `json:"up"`
	First int64  `json:"first"`
	Last  int64  `json:"last"`
	Open  bool   `json:"open"`
	Geo   uint8  `json:"geo"`
	New   bool   `json:"new"` // esta aplicación no se había conectado nunca a este sitio
	key   string
	td    uint64
	tu    uint64
	addr  netip.Addr
}

type Domain struct {
	Dom     string   `json:"dom"`
	Cat     string   `json:"cat"`
	Owner   string   `json:"owner,omitempty"`
	N       int      `json:"n"`
	Cut     int      `json:"cut"`
	Last    int64    `json:"last"`
	Blocked bool     `json:"blocked"`
	Apps    []string `json:"apps"`
}

type Event struct {
	T    int64  `json:"t"`
	Kind string `json:"kind"`
	Text string `json:"text"`
	App  string `json:"app,omitempty"`
	Dom  string `json:"dom,omitempty"` // dominio bloqueado: Text se completa con N
	N    int    `json:"n,omitempty"`
}

type Sum struct {
	Down uint64 `json:"down"`
	Up   uint64 `json:"up"`
	Trk  uint64 `json:"trk"`
	Cut  uint64 `json:"cut"`
}

type State struct {
	BlockApps map[string]string          `json:"blockApps"` // id -> nombre
	BlockDoms map[string]bool            `json:"blockDoms"`
	BlockIPs  map[string]bool            `json:"blockIPs"`
	AllowDoms map[string]bool            `json:"allowDoms"`
	Trackers  bool                       `json:"trackers"`
	Protect   map[string]json.RawMessage `json:"protect"` // id -> copia de seguridad
	Seen      map[string]int64           `json:"seen"`
	Hours     map[string]*Sum            `json:"hours"`
	DayApps   map[string]map[string]*Sum `json:"dayApps"`
	DayTrk    map[string]map[string]*Sum `json:"dayTrk"`
	DayGeo    map[string]map[uint8]*Sum  `json:"dayGeo"`
	DomApps   map[string][]string        `json:"domApps"` // quién usa cada rastreador
	Ignored   map[string]bool            `json:"ignored"`
	AutoFix   bool                       `json:"autoFix"`
	NoNotify  bool                       `json:"noNotify"`
	// Al cerrar la ventana sigue vigilando, salvo que se desactive. Hasta la 1.2 era al revés y se
	// guardaba "background": false sin que nadie lo hubiera elegido, por eso cambia de nombre.
	CloseQuits bool                       `json:"closeQuits"`
	CloseTold  bool                       `json:"closeTold"` // ya se ha avisado de que sigue abierta
	Autostart  bool                       `json:"autostart"`
	AutoVer    string                     `json:"autoVer"` // versión de la copia que arranca con Windows
	NoUpdates  bool                       `json:"noUpdates"`
	Renamed    bool                       `json:"renamed"` // ya no queda nada con el nombre anterior
	Events     []Event                    `json:"events"`
	Temp       map[string]temp            `json:"temp"`   // permitido durante un rato
	Dst        map[string][2]int32        `json:"dst"`    // aplicación|sitio -> primer y último día
	Lang       string                     `json:"lang"`   // "", es o en; vacío, el de Windows
	Since      int32                      `json:"since"`  // día desde el que se apuntan los sitios
	DayDst     map[string]map[string]*Sum `json:"dayDst"` // país|aplicación|destino
	HomeURL    string                     `json:"homeUrl"`
	HomeUser   string                     `json:"homeUser"`
	HomePass   []byte                     `json:"homePass"`
}

type Engine struct {
	mu       sync.Mutex
	st       State
	dir      string
	apps     map[string]*App
	flows    map[flowKey]*Flow
	doms     map[string]*Domain
	names    map[string]string // app|ip y |ip
	ptr      map[netip.Addr]string
	ptrQ     chan netip.Addr
	local    map[netip.Addr]bool
	hist     [][4]uint64 // t, bajada, subida, rastreadores
	events   []Event
	total    Sum
	rd, ru   uint64
	rt       uint64
	paused   bool
	cut      bool
	demo     bool
	capErr   string
	firstRun time.Time
	ruleMu   sync.Mutex
	drift    []driftRow
	checked  int64
	tips     int
	notices  chan notice
	latest   string // versión nueva disponible
}

func newEngine(dir string) (*Engine, error) {
	e := &Engine{dir: dir, apps: map[string]*App{}, flows: map[flowKey]*Flow{}, doms: map[string]*Domain{},
		names: map[string]string{}, ptr: map[netip.Addr]string{}, ptrQ: make(chan netip.Addr, 500), local: map[netip.Addr]bool{}, notices: make(chan notice, 32), drift: []driftRow{}}
	if err := os.MkdirAll(dir, 0755); err != nil {
		return nil, err
	}
	b, err := os.ReadFile(e.file())
	if err == nil {
		if err = json.Unmarshal(b, &e.st); err != nil {
			// No empezar de cero en silencio: ahí están las copias para deshacer cambios.
			return nil, errT("el archivo %s está dañado: %w", e.file(), err)
		}
	} else if !os.IsNotExist(err) {
		return nil, err
	}
	s := &e.st
	setLang(s.Lang)
	if s.Seen == nil {
		e.firstRun = time.Now()
		s.Seen = map[string]int64{}
	}
	if s.BlockApps == nil {
		s.BlockApps = map[string]string{}
	}
	for _, m := range []*map[string]bool{&s.BlockDoms, &s.BlockIPs, &s.AllowDoms} {
		if *m == nil {
			*m = map[string]bool{}
		}
	}
	if s.Protect == nil {
		s.Protect = map[string]json.RawMessage{}
	}
	if s.Hours == nil {
		s.Hours = map[string]*Sum{}
	}
	if s.DayApps == nil {
		s.DayApps = map[string]map[string]*Sum{}
	}
	if s.DayGeo == nil {
		s.DayGeo = map[string]map[uint8]*Sum{}
	}
	if s.DomApps == nil {
		s.DomApps = map[string][]string{}
	}
	if s.Ignored == nil {
		s.Ignored = map[string]bool{}
	}
	if s.Temp == nil {
		s.Temp = map[string]temp{}
	}
	if s.Dst == nil {
		s.Dst = map[string][2]int32{}
		s.Since = dayNum(time.Now())
	}
	if s.DayDst == nil {
		s.DayDst = map[string]map[string]*Sum{}
	}
	e.events = s.Events
	if s.DayTrk == nil {
		s.DayTrk = map[string]map[string]*Sum{}
	}
	return e, nil
}

func (e *Engine) file() string { return filepath.Join(e.dir, "estado.json") }

// save escribe el estado de forma atómica. Llamar con e.mu tomado.
func (e *Engine) save() error {
	e.st.Events = e.events[max(0, len(e.events)-30):]
	b, err := json.Marshal(e.st)
	if err != nil {
		return err
	}
	tmp := e.file() + ".tmp"
	if err = os.WriteFile(tmp, b, 0600); err != nil {
		return err
	}
	return os.Rename(tmp, e.file())
}

func (e *Engine) event(kind, text, app string) {
	e.events = append(e.events, Event{T: time.Now().UnixMilli(), Kind: kind, Text: text, App: app})
	if len(e.events) > 200 {
		e.events = e.events[len(e.events)-200:]
	}
}

var verRe = regexp.MustCompile(`\d+(\.\d+)+`)

func (e *Engine) app(p Proc) *App {
	id := p.Path
	if p.Svc != "" {
		id += "|" + p.Svc
	}
	a := e.apps[id]
	if a != nil {
		return a
	}
	now := time.Now()
	_, bl := e.st.BlockApps[id]
	a = &App{ID: id, Name: p.Name, Path: p.Path, Svc: p.Svc, First: now.UnixMilli(), Blocked: bl}
	e.apps[id] = a
	if t, ok := e.st.Seen[id]; ok {
		a.First = t
	} else {
		e.st.Seen[id] = a.First
		if e.firstRun.IsZero() || now.Sub(e.firstRun) > 3*time.Minute {
			e.event("new", p.Name+" se conecta por primera vez", id)
			e.notify(newAppTitle, p.Name)
		}
		// Una app bloqueada que se actualiza cambia de carpeta (Discord\app-1.0.9): se vuelve a bloquear.
		for old, name := range e.st.BlockApps {
			if !bl && old != id && strings.EqualFold(verRe.ReplaceAllString(old, "#"), verRe.ReplaceAllString(id, "#")) {
				go func() {
					if err := e.BlockApp(id, true); err == nil {
						e.mu.Lock()
						e.event("block", name+" se ha actualizado y se ha vuelto a bloquear", id)
						e.mu.Unlock()
					}
				}()
				break
			}
		}
	}
	return a
}

func isLAN(a netip.Addr) bool {
	return a.IsPrivate() || a.IsLinkLocalUnicast() || a.IsMulticast() || a.IsLinkLocalMulticast() || a == netip.AddrFrom4([4]byte{255, 255, 255, 255})
}

// flow devuelve el flujo, creándolo si no existe. Llamar con e.mu tomado.
func (e *Engine) flow(p Proc, proto string, ip netip.Addr, port uint16) *Flow {
	a := e.app(p)
	k := flowKey{a.ID, proto, ip, port}
	f := e.flows[k]
	if f == nil {
		now := time.Now().UnixMilli()
		f = &Flow{App: a.ID, IP: ip.String(), Port: port, Proto: proto, First: now, Last: now, addr: ip, Geo: countryOf(ip)}
		if isLAN(ip) {
			f.Cat = "lan"
		}
		e.flows[k] = f
		e.resolve(f)
	}
	return f
}

func (e *Engine) resolve(f *Flow) {
	if f.Dom != "" && !f.PTR {
		return
	}
	d := e.names[f.App+"|"+f.IP]
	if d == "" {
		d = e.names["|"+f.IP]
	}
	if d != "" {
		f.Dom, f.PTR = d, false
	} else if n, ok := e.ptr[f.addr]; ok {
		f.Dom, f.PTR = n, n != ""
	} else if !e.demo && !f.addr.IsMulticast() {
		select {
		case e.ptrQ <- f.addr:
			e.ptr[f.addr] = ""
		default:
		}
	}
	if f.Cat != "lan" && f.Dom != "" {
		f.Cat, f.Owner = classify(f.Dom)
	}
}

func (e *Engine) Traffic(p Proc, proto string, a1 netip.Addr, p1 uint16, a2 netip.Addr, p2 uint16, size uint32, up bool) {
	a1, a2 = a1.Unmap(), a2.Unmap()
	if a1.IsLoopback() || a2.IsLoopback() {
		return
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	if e.paused {
		return
	}
	// Según el evento, el extremo remoto puede venir en cualquiera de los dos campos.
	ip, port := a1, p1
	if e.local[a1] {
		if e.local[a2] {
			return
		}
		ip, port = a2, p2
	}
	if ip.IsUnspecified() {
		return
	}
	f := e.flow(p, proto, ip, port)
	if up {
		f.tu += uint64(size)
	} else {
		f.td += uint64(size)
	}
	f.Last = time.Now().UnixMilli()
}

func (e *Engine) DNS(p Proc, name string, ips []netip.Addr) {
	name = strings.ToLower(strings.TrimSuffix(name, "."))
	if name == "" || !strings.Contains(name, ".") || strings.HasSuffix(name, ".arpa") {
		return
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	if e.paused {
		return
	}
	a := e.app(p)
	d := e.doms[name]
	if d == nil {
		if len(e.doms) > 5000 {
			e.pruneDoms()
		}
		c, o := classify(name)
		d = &Domain{Dom: name, Cat: c, Owner: o}
		e.doms[name] = d
	}
	d.N++
	d.Last = time.Now().UnixMilli()
	if !contains(d.Apps, a.Name) && len(d.Apps) < 8 {
		d.Apps = append(d.Apps, a.Name)
	}
	if d.Cat != "" {
		if l := e.st.DomApps[name]; !contains(l, a.Name) && len(l) < 8 && len(e.st.DomApps) < 3000 {
			e.st.DomApps[name] = append(l, a.Name)
		}
	}
	blocked := e.domBlocked(name)
	for _, ip := range ips {
		ip = ip.Unmap()
		if ip.IsUnspecified() {
			blocked = true
			continue
		}
		if ip.IsLoopback() {
			continue
		}
		if len(e.names) > 30000 {
			e.names = map[string]string{}
		}
		e.names[a.ID+"|"+ip.String()] = name
		e.names["|"+ip.String()] = name
	}
	if blocked {
		d.Cut++
		e.cutEvent(name)
		e.total.Cut++
		e.hour(time.Now()).Cut++
	}
}

func (e *Engine) pruneDoms() {
	l := make([]*Domain, 0, len(e.doms))
	for _, d := range e.doms {
		l = append(l, d)
	}
	sort.Slice(l, func(i, j int) bool { return l[i].Last < l[j].Last })
	for _, d := range l[:len(l)/3] {
		delete(e.doms, d.Dom)
	}
}

func contains(l []string, s string) bool {
	for _, x := range l {
		if x == s {
			return true
		}
	}
	return false
}

func (e *Engine) domBlocked(d string) bool {
	if e.st.BlockDoms[d] {
		return true
	}
	return e.st.Trackers && !e.st.AllowDoms[d] && contains(hostsTrackers, d)
}

func (e *Engine) hour(t time.Time) *Sum {
	k := t.Format("2006-01-02T15")
	h := e.st.Hours[k]
	if h == nil {
		h = &Sum{}
		e.st.Hours[k] = h
	}
	return h
}

func add[K comparable](m map[string]map[K]*Sum, day string, key K, d, u, t uint64) {
	if m[day] == nil {
		m[day] = map[K]*Sum{}
	}
	s := m[day][key]
	if s == nil {
		if len(m[day]) > 500 {
			return
		}
		s = &Sum{}
		m[day][key] = s
	}
	s.Down += d
	s.Up += u
	s.Trk += t
}

func (e *Engine) SetOpen(rows []TCPRow) {
	e.mu.Lock()
	defer e.mu.Unlock()
	if e.paused {
		return
	}
	for _, f := range e.flows {
		if f.Proto == "TCP" {
			f.Open = false
		}
	}
	for _, r := range rows {
		ip := r.Remote.Unmap()
		if ip.IsLoopback() || ip.IsUnspecified() || e.local[ip] {
			continue
		}
		e.flow(r.Proc, "TCP", ip, r.Port).Open = true
	}
}

func (e *Engine) tick(now time.Time) {
	e.mu.Lock()
	defer e.mu.Unlock()
	ms := now.UnixMilli()
	for _, a := range e.apps {
		a.RD, a.RU, a.Conns = 0, 0, 0
	}
	e.rd, e.ru, e.rt = 0, 0, 0
	day := now.Format("2006-01-02")
	h := e.hour(now)
	for k, f := range e.flows {
		e.resolve(f)
		f.RD, f.RU = f.td, f.tu
		f.td, f.tu = 0, 0
		a := e.apps[f.App]
		if f.Proto == "UDP" || e.demo {
			f.Open = ms-f.Last < 30000
		}
		if f.Open {
			a.Conns++
		}
		e.markNew(f, a, now)
		if s := f.RD + f.RU; s > 0 {
			f.Down += f.RD
			f.Up += f.RU
			a.Down += f.RD
			a.Up += f.RU
			a.RD += f.RD
			a.RU += f.RU
			a.Last = ms
			e.rd += f.RD
			e.ru += f.RU
			t := uint64(0)
			if f.Cat != "" && f.Cat != "lan" {
				t = s
				a.Trk += s
				e.rt += s
				add(e.st.DayTrk, day, f.Dom, f.RD, f.RU, s)
			}
			add(e.st.DayApps, day, a.Name, f.RD, f.RU, t)
			if f.Geo != 0 {
				d := f.Dom
				if d == "" || f.PTR { // un nombre deducido no sirve para bloquear
					d = f.IP
				}
				add(e.st.DayDst, day, fmt.Sprintf("%d|%s|%s", f.Geo, a.Name, d), f.RD, f.RU, t)
				add(e.st.DayGeo, day, f.Geo, f.RD, f.RU, t)
			}
		}
		if !f.Open && ms-f.Last > 15*60000 {
			delete(e.flows, k)
		}
	}
	for _, s := range []*Sum{&e.total, h} {
		s.Down += e.rd
		s.Up += e.ru
		s.Trk += e.rt
	}
	e.hist = append(e.hist, [4]uint64{uint64(ms), e.rd, e.ru, e.rt})
	if len(e.hist) > 3600 {
		e.hist = e.hist[len(e.hist)-3600:]
	}
}

func (e *Engine) refreshLocal() {
	m := map[netip.Addr]bool{}
	as, _ := net.InterfaceAddrs()
	for _, a := range as {
		if p, err := netip.ParsePrefix(a.String()); err == nil {
			m[p.Addr().Unmap().WithZone("")] = true
		}
	}
	e.mu.Lock()
	e.local = m
	e.mu.Unlock()
}

func (e *Engine) run() {
	e.refreshLocal()
	for i := 0; i < 4; i++ {
		go func() {
			for ip := range e.ptrQ {
				ctx, c := context.WithTimeout(context.Background(), 4*time.Second)
				n, err := net.DefaultResolver.LookupAddr(ctx, ip.String())
				c()
				if err == nil && len(n) > 0 {
					e.mu.Lock()
					if len(e.ptr) > 20000 {
						e.ptr = map[netip.Addr]string{}
					}
					e.ptr[ip] = strings.ToLower(strings.TrimSuffix(n[0], "."))
					e.mu.Unlock()
				}
			}
		}()
	}
	go func() {
		n := 0
		for now := range time.Tick(time.Second) {
			e.tick(now)
			n++
			if n%5 == 0 {
				e.refreshLocal()
				go e.endTemps(false)
			}
			if n%60 == 0 {
				e.mu.Lock()
				lim := now.AddDate(0, 0, -60).Format("2006-01-02")
				for k := range e.st.Hours {
					if k < lim {
						delete(e.st.Hours, k)
					}
				}
				for _, m := range []map[string]map[string]*Sum{e.st.DayApps, e.st.DayTrk} {
					for k := range m {
						if k < lim {
							delete(m, k)
						}
					}
				}
				for k := range e.st.DayGeo {
					if k < lim {
						delete(e.st.DayGeo, k)
					}
				}
				e.prune(now)
				if !e.demo {
					e.save()
				}
				e.mu.Unlock()
				l := e.advise()
				e.mu.Lock()
				e.tips = len(l)
				e.mu.Unlock()
			}
		}
	}()
}

// ---------- Reglas ----------

// sys ejecuta un cambio en el sistema; en demostración no hace nada.
func (e *Engine) sys(f func() error) error {
	if e.demo {
		return nil
	}
	return f()
}

func ruleName(kind, v string) string { return appName + " " + kind + ": " + v }

var vitalSvc = map[string]bool{"dnscache": true, "dhcp": true, "nlasvc": true, "bfe": true, "mpssvc": true}

func (e *Engine) BlockApp(id string, on bool) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	path, svc, _ := strings.Cut(id, "|")
	e.mu.Lock()
	a := e.apps[id]
	name, was := e.st.BlockApps[id]
	if a != nil {
		name = a.Name
	}
	e.mu.Unlock()
	if a == nil && !was {
		return errT("no conozco esa aplicación")
	}
	if on {
		if !strings.Contains(path, `\`) {
			return errT("%s es parte del núcleo de Windows y no se puede bloquear como aplicación; bloquea el destino", shown(name))
		}
		if strings.EqualFold(filepath.Base(strings.ReplaceAll(path, `\`, "/")), "svchost.exe") {
			if svc == "" || strings.Contains(svc, ",") {
				return errT("este proceso aloja varios servicios de Windows a la vez; bloquea el destino en su lugar")
			}
			if vitalSvc[strings.ToLower(svc)] {
				return errT("sin el servicio %s te quedarías sin conexión, así que no se bloquea", svc)
			}
		}
	}
	if err := e.sys(func() error { return fwApp(ruleName("app", id), path, svc, on) }); err != nil {
		return err
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	if on {
		e.st.BlockApps[id] = name
		e.event("block", "Has bloqueado "+name, id)
	} else {
		delete(e.st.BlockApps, id)
		e.event("allow", "Has desbloqueado "+name, id)
	}
	if a != nil {
		a.Blocked = on
	}
	return e.save()
}

func (e *Engine) BlockIP(s string, on bool) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	ip, err := netip.ParseAddr(s)
	if err != nil || ip.IsLoopback() || ip.IsUnspecified() {
		return errT("la IP %q no es válida", s)
	}
	s = ip.String()
	if err := e.sys(func() error { return fwIP(ruleName("ip", s), s, on) }); err != nil {
		return err
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	if on {
		e.st.BlockIPs[s] = true
		e.event("block", "IP "+s+" bloqueada", "")
	} else {
		delete(e.st.BlockIPs, s)
		e.event("allow", "IP "+s+" permitida", "")
	}
	return e.save()
}

var domRe = regexp.MustCompile(`^([a-z0-9_]([a-z0-9_-]{0,61}[a-z0-9_])?\.)+[a-z0-9-]{2,63}$`)

func (e *Engine) BlockDomain(d string, on bool) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	d = strings.ToLower(strings.TrimSpace(d))
	if !domRe.MatchString(d) || len(d) > 253 {
		return errT("el dominio %q no es válido", d)
	}
	if on && isMicrosoft(d) {
		return errT("Defender revierte los bloqueos de dominios de Microsoft; usa las opciones de Protección o bloquea la aplicación que lo consulta")
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	wasB, wasA := e.st.BlockDoms[d], e.st.AllowDoms[d]
	delete(e.st.BlockDoms, d)
	delete(e.st.AllowDoms, d)
	if on {
		if !e.domBlocked(d) {
			e.st.BlockDoms[d] = true
		}
	} else if contains(hostsTrackers, d) {
		e.st.AllowDoms[d] = true
	}
	if err := e.writeHosts(); err != nil {
		set(e.st.BlockDoms, d, wasB)
		set(e.st.AllowDoms, d, wasA)
		return err
	}
	if on {
		e.event("block", d+" bloqueado", "")
	} else {
		e.event("allow", d+" permitido", "")
	}
	return e.save()
}

func set(m map[string]bool, k string, v bool) {
	if v {
		m[k] = true
	} else {
		delete(m, k)
	}
}

func (e *Engine) SetTrackers(on bool) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	e.mu.Lock()
	defer e.mu.Unlock()
	was := e.st.Trackers
	e.st.Trackers = on
	if err := e.writeHosts(); err != nil {
		e.st.Trackers = was
		return err
	}
	return e.save()
}

const hStart, hEnd = "# >>> Chivato >>>", "# <<< Chivato <<<"

// rewriteHosts quita nuestro bloque y, si hay dominios, lo añade al final. No toca nada más.
func rewriteHosts(old string, doms []string) (string, error) {
	for _, m := range [][2]string{{hStart, hEnd}, {oldStart, oldEnd}} {
		i := strings.Index(old, m[0])
		if i < 0 {
			continue
		}
		j := strings.Index(old, m[1])
		if j < i {
			return "", errT("el bloque de Chivato en el archivo hosts está incompleto; revísalo a mano")
		}
		rest := strings.TrimPrefix(old[j+len(m[1]):], "\r\n")
		old = strings.TrimSuffix(old[:i], "\r\n") + rest
	}
	if len(doms) == 0 {
		return old, nil
	}
	var b strings.Builder
	b.WriteString(old + "\r\n" + hStart + "\r\n")
	for _, d := range doms {
		b.WriteString("0.0.0.0 " + d + "\r\n:: " + d + "\r\n")
	}
	b.WriteString(hEnd + "\r\n")
	return b.String(), nil
}

// hostsWant calcula el contenido que debe tener el archivo hosts.
func (e *Engine) hostsWant(old string) (string, error) {
	var l []string
	for d := range e.st.BlockDoms {
		l = append(l, d)
	}
	if e.st.Trackers {
		for _, d := range hostsTrackers {
			if !e.st.AllowDoms[d] && !e.st.BlockDoms[d] {
				l = append(l, d)
			}
		}
	}
	sort.Strings(l)
	return rewriteHosts(old, l)
}

func (e *Engine) hostsOK() bool {
	old, err := os.ReadFile(hostsPath())
	if err != nil {
		return false
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	w, err := e.hostsWant(string(old))
	// El orden de los bloques puede cambiar si otro programa añade líneas detrás.
	return err == nil && len(w) == len(old)
}

func (e *Engine) writeHosts() error {
	if e.demo {
		return nil
	}
	p := hostsPath()
	old, err := os.ReadFile(p)
	if err != nil && !os.IsNotExist(err) {
		return errT("no se puede leer el archivo hosts: %w", err)
	}
	nw, err := e.hostsWant(string(old))
	if err != nil {
		return err
	}
	if nw == string(old) {
		return nil
	}
	bak := filepath.Join(e.dir, "hosts.original")
	if _, err := os.Stat(bak); os.IsNotExist(err) {
		if err := os.WriteFile(bak, old, 0644); err != nil {
			return err
		}
	}
	if err := os.WriteFile(p, []byte(nw), 0644); err != nil {
		return errT("no se puede escribir el archivo hosts (¿lo protege el antivirus?): %w", err)
	}
	flushDNS()
	return nil
}

func (e *Engine) Cut(on bool) error {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	if err := e.sys(func() error { return fwAll(ruleName("corte", "todo"), on) }); err != nil {
		return err
	}
	if !on && !e.demo {
		flushDNS() // sin esto Windows recuerda un rato los fallos de mientras no había conexión
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	e.cut = on
	if on {
		e.event("block", "Conexión cortada para todo el PC", "")
	} else {
		e.event("allow", "Conexión restablecida", "")
	}
	return nil
}

func (e *Engine) Protect(id string, on bool) error {
	if id == "trackers" {
		return e.SetTrackers(on)
	}
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	e.mu.Lock()
	bak, was := e.st.Protect[id]
	e.mu.Unlock()
	if on == was {
		return nil
	}
	if on {
		b, err := protectBackup(id)
		if err != nil {
			return err
		}
		// La copia se guarda antes de tocar nada, para poder deshacer aunque falle a medias.
		e.mu.Lock()
		e.st.Protect[id] = b
		err = e.save()
		e.mu.Unlock()
		if err != nil {
			return errT("no se pudo guardar la copia de seguridad, no se ha cambiado nada: %w", err)
		}
		return e.sys(func() error { return protectApply(id) })
	}
	if err := e.sys(func() error { return protectRevert(id, bak) }); err != nil {
		return err
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	delete(e.st.Protect, id)
	e.dropDrift(id)
	return e.save()
}

// RevertAll deshace todas las reglas y protecciones, y devuelve lo que no se haya podido deshacer.
func (e *Engine) RevertAll() (errs []string) {
	e.mu.Lock()
	var apps, doms, ips, prots []string
	for k := range e.st.BlockApps {
		apps = append(apps, k)
	}
	for k := range e.st.BlockDoms {
		doms = append(doms, k)
	}
	for k := range e.st.BlockIPs {
		ips = append(ips, k)
	}
	for k := range e.st.Protect {
		prots = append(prots, k)
	}
	cut := e.cut
	e.mu.Unlock()
	try := func(err error) {
		if err != nil {
			errs = append(errs, err.Error())
		}
	}
	if cut {
		try(e.Cut(false))
	}
	for _, k := range apps {
		try(e.BlockApp(k, false))
	}
	for _, k := range ips {
		try(e.BlockIP(k, false))
	}
	for _, k := range doms {
		try(e.BlockDomain(k, false))
	}
	e.mu.Lock()
	e.st.AllowDoms = map[string]bool{}
	e.st.Temp = map[string]temp{}
	e.mu.Unlock()
	try(e.SetTrackers(false))
	for _, k := range prots {
		try(e.Protect(k, false))
	}
	return
}

func (e *Engine) dropDrift(id string) {
	l := []driftRow{}
	for _, d := range e.drift {
		if d.ID != id {
			l = append(l, d)
		}
	}
	e.drift = l
}
