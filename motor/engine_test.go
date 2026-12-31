package main

import (
	"net/netip"
	"testing"
	"time"
)

func TestHosts(t *testing.T) {
	for _, o := range []string{"", "127.0.0.1 x", "127.0.0.1 x\r\n", "a\n\n"} {
		n, _ := rewriteHosts(o, []string{"a.com"})
		n2, _ := rewriteHosts(n, []string{"b.com", "c.com"})
		b, err := rewriteHosts(n2, nil)
		if err != nil || b != o {
			t.Fatalf("%q -> %q (%v)", o, b, err)
		}
	}
	if _, err := rewriteHosts("x\r\n"+hStart+"\r\n0.0.0.0 a", nil); err == nil {
		t.Fatal("bloque incompleto aceptado")
	}
}

func TestTraffic(t *testing.T) {
	e, err := newEngine(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	e.demo = true
	me, r := netip.MustParseAddr("192.168.1.10"), netip.MustParseAddr("142.250.1.1")
	e.local[me] = true
	p := Proc{Name: "X", Path: `C:\x.exe`}
	e.DNS(p, "www.google-analytics.com.", []netip.Addr{r})
	e.Traffic(p, "TCP", r, 443, me, 5000, 100, true)
	e.Traffic(p, "TCP", me, 5000, r, 443, 900, false) // extremos al revés
	e.Traffic(p, "TCP", me, 1, me, 2, 900, false)
	e.tick(time.Now())
	if len(e.flows) != 1 || e.total != (Sum{Down: 900, Up: 100, Trk: 1000}) {
		t.Fatalf("%d flujos, %+v", len(e.flows), e.total)
	}
	for _, f := range e.flows {
		if f.Cat != "ana" || f.Owner != "Google" || f.Port != 443 {
			t.Fatalf("%+v", f)
		}
	}
	e.mu.Lock()
	err = e.save()
	e.mu.Unlock()
	if err != nil {
		t.Fatal(err)
	}
	e2, err := newEngine(e.dir)
	if err != nil || e2.st.Seen[`C:\x.exe`] == 0 {
		t.Fatal("no recupera el estado", err)
	}
}

func TestClassify(t *testing.T) {
	if c, _ := classify("notsentry.io"); c != "" {
		t.Fatal("sufijo parcial")
	}
	if c, _ := classify("v10.events.data.microsoft.com"); c != "tele" {
		t.Fatal("microsoft")
	}
	for _, d := range hostsTrackers {
		if isMicrosoft(d) || !domRe.MatchString(d) {
			t.Fatal(d)
		}
	}
}
