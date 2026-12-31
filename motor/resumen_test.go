package main

import (
	"net/netip"
	"testing"
	"time"
)

var (
	tMe = netip.MustParseAddr("192.168.1.10")
	tIP = netip.MustParseAddr("142.250.184.14")
)

func TestAllowFor(t *testing.T) {
	e := eng4(t)
	p := Proc{Name: "Discord", Path: `C:\d.exe`}
	e.DNS(p, "a.com", nil)
	e.st.Trackers = true
	for _, c := range [][2]string{{"app", p.Path}, {"ip", "9.9.9.9"}, {"domain", "ejemplo.com"}, {"domain", hostsTrackers[0]}} {
		k, v := c[0], c[1]
		is := func() bool {
			_, a := e.st.BlockApps[v]
			return a || e.st.BlockIPs[v] || k == "domain" && e.domBlocked(v)
		}
		if err := e.block(k, v, true); err != nil {
			t.Fatal(err)
		}
		if err := e.allowFor(k, v, 10*time.Minute); err != nil || is() || len(e.st.Temp) != 1 {
			t.Fatal(k, "no se permite", err)
		}
		e.endTemps(false)
		if is() {
			t.Fatal(k, "se bloquea antes de tiempo")
		}
		e.st.Temp[k+"|"+v] = temp{v, 1}
		if k == "app" {
			delete(e.apps, v) // como si se hubiera reiniciado el PC
		}
		e.endTemps(false)
		if !is() || len(e.st.Temp) != 0 {
			t.Fatal(k, "no se vuelve a bloquear", e.st.Temp)
		}
		// Al cerrar el programa se vuelve a bloquear sin esperar.
		if k != "app" {
			e.allowFor(k, v, 10*time.Minute)
			e.endTemps(true)
			if !is() {
				t.Fatal(k, "queda permitido al cerrar")
			}
		}
	}
	if len(e.st.AllowDoms) != 0 {
		t.Fatal("queda un permiso", e.st.AllowDoms)
	}
	if e.allowFor("ip", "1.2.3.4", time.Minute) == nil || len(e.st.Temp) != 0 {
		t.Fatal("permite algo que no estaba bloqueado")
	}
}

func TestNewSites(t *testing.T) {
	for d, w := range map[string]string{"a.b.googlevideo.com": "googlevideo.com", "www.bbc.co.uk": "bbc.co.uk", "x.com": "x.com", "www.agenciatributaria.gob.es": "agenciatributaria.gob.es", "com": "com"} {
		if s := site(d); s != w {
			t.Errorf("%s: %s", d, s)
		}
	}
	e := eng4(t)
	see := func(app, dom string, ip string) bool {
		a := netip.MustParseAddr(ip)
		p := Proc{Name: app, Path: app}
		e.DNS(p, dom, []netip.Addr{a})
		e.Traffic(p, "TCP", a, 443, tMe, 1, 100, true)
		e.tick(time.Now())
		for _, f := range e.flows {
			if f.App == app && f.Dom == dom {
				return f.New
			}
		}
		t.Fatal("falta", dom)
		return false
	}
	if see("Steam", "a.steam.com", "1.0.0.1") {
		t.Error("el primer día no debe marcar nada")
	}
	e.st.Since -= 5
	e.st.Dst["Steam|steam.com"] = [2]int32{e.st.Since, e.st.Since}
	if see("Steam", "b.steam.com", "1.0.0.2") || !see("Steam", "otro.com", "1.0.0.3") || see("Google Chrome", "otro.com", "1.0.0.4") {
		t.Error("marca mal los sitios nuevos")
	}
}

func TestSummary(t *testing.T) {
	e := eng4(t)
	p := Proc{Name: "Chrome", Path: "chrome"}
	e.DNS(p, "www.google-analytics.com", []netip.Addr{tIP})
	e.Traffic(p, "TCP", tIP, 443, tMe, 1, 5000, true)
	now := time.Now()
	e.tick(now)
	if s := e.today(now); s.Up != 5000 || s.Trk != 5000 {
		t.Fatalf("%+v", s)
	}
	o := e.owners(now)
	if len(o) != 1 || o[0].N != "Google" || o[0].Blocked {
		t.Fatalf("%+v", o)
	}
	c := e.country(int(countryOf(tIP)), 7)
	if len(c) != 1 || c[0].Dom != "www.google-analytics.com" || c[0].App != "Chrome" || c[0].V != 5000 {
		t.Fatalf("%+v", c)
	}
	if err := e.blockOwner("Google", true); err != nil || !e.owners(now)[0].Blocked || !e.country(int(countryOf(tIP)), 1)[0].Blocked {
		t.Fatal("no bloquea la empresa", err)
	}
	for i := 0; i < 3; i++ {
		e.DNS(p, "www.google-analytics.com", nil)
	}
	if v := e.events[len(e.events)-1].text(); v != "www.google-analytics.com bloqueado 3 veces" {
		t.Fatal(v)
	}
	if err := e.blockOwner("Google", false); err != nil || e.owners(now)[0].Blocked {
		t.Fatal("no permite la empresa", err)
	}
}

func TestCompare(t *testing.T) {
	e := eng4(t)
	now := time.Date(2026, 3, 18, 10, 30, 0, 0, time.Local)
	put := func(back, h int, v uint64) {
		e.st.Hours[time.Date(2026, 3, 18-back, h, 0, 0, 0, time.Local).Format("2006-01-02T15")] = &Sum{Trk: v}
	}
	put(0, 9, 10)
	put(6, 0, 5)
	put(7, 10, 100)
	put(7, 11, 1000) // la semana pasada, más tarde que ahora: no cuenta
	if _, _, ok := e.compare(now, 7); ok {
		t.Fatal("compara sin datos de toda la semana anterior")
	}
	put(13, 0, 7)
	if c, p, ok := e.compare(now, 7); !ok || c.Trk != 15 || p.Trk != 107 {
		t.Fatal(c, p, ok)
	}
}

func TestQuietApps(t *testing.T) {
	e := eng4(t)
	for i, f := range []Flow{{App: "a", Dom: "x.com", Cat: "ads"}, {App: "a", Dom: "y.com", Cat: "tele"}, {App: "a", Dom: "z.com"}, {App: "b", Dom: "x.com", Cat: "ads"}} {
		e.flows[flowKey{app: f.App, port: uint16(i)}] = &f
	}
	e.st.BlockDoms["x.com"] = true
	if q := e.quietApps(); q["a"] || !q["b"] {
		t.Fatal("con un rastreador sin bloquear sigue rastreando", q)
	}
	e.st.BlockDoms["y.com"] = true
	if q := e.quietApps(); !q["a"] || q["c"] {
		t.Fatal("con todos bloqueados deja de rastrear", q)
	}
}
