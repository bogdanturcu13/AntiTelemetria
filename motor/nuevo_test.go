package main

import (
	"net/netip"
	"strings"
	"testing"
	"time"
)

func TestCountry(t *testing.T) {
	for ip, cc := range map[string]string{"193.110.128.109": "ES", "133.11.0.1": "JP", "200.160.2.3": "BR", "2a00:1450:4003:80f::200e": "", "2001:2000::1": "SE", "192.168.1.1": "", "127.0.0.1": "", "::1": "", "255.255.255.255": "", "0.0.0.1": ""} {
		c, n := countryLine(countryOf(netip.MustParseAddr(ip)))
		if cc != "" && c != cc || strings.HasPrefix(ip, "192.168") && c != "" {
			t.Errorf("%s = %s %s, quería %s", ip, c, n, cc)
		}
		t.Log(ip, c, n)
	}
	ip := netip.MustParseAddr("142.250.184.14")
	if n := testing.AllocsPerRun(100, func() { countryOf(ip) }); n != 0 {
		t.Error("asigna memoria", n)
	}
}

func BenchmarkCountry(b *testing.B) {
	ip := netip.MustParseAddr("142.250.184.14")
	for i := 0; i < b.N; i++ {
		countryOf(ip)
	}
}

func eng4(t *testing.T) *Engine {
	e, err := newEngine(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	e.demo = true
	return e
}

func TestAdvice(t *testing.T) {
	e := eng4(t)
	d := Proc{Name: "Discord", Path: `C:\d.exe`}
	ip := netip.MustParseAddr("34.120.195.249")
	e.DNS(d, "o64374.ingest.sentry.io", []netip.Addr{ip})
	e.DNS(d, "graph.instagram.com", nil)
	e.DNS(d, "v10.events.data.microsoft.com", nil)
	e.Traffic(d, "TCP", ip, 443, netip.MustParseAddr("192.168.1.10"), 1, 2000000, true)
	e.tick(time.Now())
	find := func(id string) *advice {
		for _, a := range e.advise() {
			if a.ID == id {
				return &a
			}
		}
		return nil
	}
	a := find("dom:Sentrytele")
	if a == nil || !strings.Contains(a.Why, "Discord envía") || !strings.Contains(a.Why, "2 MB") || !a.Safe {
		t.Fatalf("%+v", a)
	}
	for _, x := range e.advise() {
		if strings.Contains(strings.Join(x.Doms, " "), "instagram") || strings.Contains(strings.Join(x.Doms, " "), "microsoft") {
			t.Fatal("no debe recomendarse", x)
		}
	}
	if find("prot:win") == nil {
		t.Fatal("falta Windows")
	}
	if err := e.follow("dom:Sentrytele"); err != nil || find("dom:Sentrytele") != nil || !e.st.BlockDoms["o64374.ingest.sentry.io"] {
		t.Fatal("no aplica", err)
	}
	if err := e.follow("prot:win"); err != nil || find("prot:win") != nil || find("prot:tasks") == nil {
		t.Fatal("no aplica la protección", err)
	}
	e.st.Ignored["prot:tasks"] = true
	if find("prot:tasks") != nil {
		t.Fatal("no respeta ignorar")
	}
}

func TestNotices(t *testing.T) {
	e := eng4(t)
	e.firstRun = time.Time{} // no es la primera vez que se abre
	for _, n := range []string{"A", "B", "C", "D"} {
		e.DNS(Proc{Name: n, Path: `C:\` + n}, "a.com", nil)
	}
	n := e.nextNotice()
	if n.Title != "4 aplicaciones nuevas con conexión" || n.Text != "A, B, C y 1 más" {
		t.Fatalf("%+v", n)
	}
	e.st.NoNotify = true
	e.notify("x", "y")
	if len(e.notices) != 0 {
		t.Fatal("avisa estando desactivado")
	}
}
