package main

import (
	"fmt"
	"math"
	"math/rand"
	"net/netip"
	"time"
)

// En la demostración, una actualización ficticia revierte la telemetría de Windows.
var demoDrift = true

// Datos simulados para --demo: no toca la red ni el sistema.
func (e *Engine) runDemo() {
	type dst struct {
		dom      string
		down, up float64
		every    int
	}
	type da struct {
		p Proc
		d []dst
	}
	pf := `C:\Program Files\`
	l := []da{
		{Proc{Name: "Google Chrome", Path: pf + `Google\Chrome\Application\chrome.exe`}, []dst{{"rr4---sn-h5q7knes.googlevideo.com", 2.4e6, 3e4, 1}, {"www.youtube.com", 6e4, 9e3, 2}, {"www.google-analytics.com", 900, 4e3, 4}, {"securepubads.g.doubleclick.net", 2e4, 3e3, 5}, {"github.com", 3e4, 5e3, 6}, {"static.hotjar.com", 9e3, 2e3, 9}}},
		{Proc{Name: "Discord", Path: `C:\Users\demo\AppData\Local\Discord\app-1.0.91\Discord.exe`}, []dst{{"gateway.discord.gg", 6e3, 2e3, 1}, {"cdn.discordapp.com", 1e5, 2e3, 5}, {"o64374.ingest.sentry.io", 300, 5e3, 12}}},
		{Proc{Name: "Spotify", Path: `C:\Users\demo\AppData\Roaming\Spotify\Spotify.exe`}, []dst{{"audio-fa.scdn.co", 3.2e5, 4e3, 3}, {"log.spotify.com", 200, 3e3, 7}}},
		{Proc{Name: "Servicio DiagTrack", Path: `C:\Windows\System32\svchost.exe`, Svc: "DiagTrack"}, []dst{{"v10.events.data.microsoft.com", 900, 1.8e4, 4}, {"settings-win.data.microsoft.com", 3e3, 900, 15}}},
		{Proc{Name: "NVIDIA Container", Path: pf + `NVIDIA Corporation\NvContainer\nvcontainer.exe`}, []dst{{"events.telemetry.data.nvidia.com", 300, 6e3, 8}, {"gfwsl.geforce.com", 3e3, 900, 20}}},
		{Proc{Name: "Steam", Path: `C:\Program Files (x86)\Steam\steam.exe`}, []dst{{"cache7-mad1.steamcontent.com", 5.5e6, 5e4, 1}, {"api.steampowered.com", 3e3, 900, 6}}},
		{Proc{Name: "Visual Studio Code", Path: `C:\Users\demo\AppData\Local\Programs\Microsoft VS Code\Code.exe`}, []dst{{"dc.services.visualstudio.com", 200, 7e3, 6}, {"marketplace.visualstudio.com", 2e4, 2e3, 9}}},
		{Proc{Name: "Microsoft OneDrive", Path: pf + `Microsoft OneDrive\OneDrive.exe`}, []dst{{"skydrive.wns.windows.com", 2e3, 900, 5}, {"storage.live.com", 9e3, 3.1e5, 2}}},
		{Proc{Name: "Sistema de Windows", Path: "Sistema"}, []dst{{"router.lan", 1500, 900, 3}}},
	}
	me := netip.MustParseAddr("192.168.1.10")
	e.mu.Lock()
	e.local[me] = true
	now := time.Now()
	for h := 0; h < 24*60; h++ {
		t := now.Add(-time.Duration(h) * time.Hour)
		k := math.Max(0.03, math.Sin(float64(t.Hour()-7)/17*math.Pi)) * (0.5 + rand.Float64())
		s := e.hour(t)
		s.Down, s.Up, s.Trk, s.Cut = uint64(k*2.6e9), uint64(k*3e8), uint64(k*2.4e7*(1+float64(h)/2000)), uint64(k*300)
		if h%24 == 0 {
			for i, cc := range []string{"142.250.184.14", "140.82.121.3", "155.133.246.35", "146.75.122.248", "20.189.173.10", "133.11.0.1", "200.160.2.3", "202.12.27.33", "5.255.255.5", "223.5.5.5", "41.0.0.1", "1.1.1.1"} {
				add(e.st.DayGeo, t.Format("2006-01-02"), countryOf(netip.MustParseAddr(cc)), uint64(rand.Float64()*3e9/float64(i*i+1)), uint64(rand.Float64()*2e8/float64(i+1)), uint64(rand.Float64()*8e6/float64(i+1)))
			}
			for i, a := range l {
				add(e.st.DayApps, t.Format("2006-01-02"), a.p.Name, uint64(rand.Float64()*4e9/float64(i+1)), uint64(rand.Float64()*4e8/float64(i+1)), uint64(rand.Float64()*2e7))
				for _, d := range a.d {
					if c, _ := classify(d.dom); c != "" {
						add(e.st.DayTrk, t.Format("2006-01-02"), d.dom, 0, 0, uint64((0.5+rand.Float64())*2.2e7*math.Max(0.3, 1-float64(len(d.dom)%7)/7)))
					}
				}
			}
		}
	}
	for i := 600; i > 0; i-- {
		v := math.Max(0, 3e6+2.5e6*math.Sin(float64(i)/40)+1.5e6*math.Sin(float64(i)/7)) * (0.7 + rand.Float64()*0.5)
		e.hist = append(e.hist, [4]uint64{uint64(now.Add(-time.Duration(i) * time.Second).UnixMilli()), uint64(v), uint64(v * 0.12), uint64(rand.Float64() * 6e4)})
	}
	// Un mes de historia: solo un par de sitios son nuevos hoy.
	e.st.Since -= 30
	n := 0
	for _, a := range l {
		for _, d := range a.d {
			if d.dom != "gfwsl.geforce.com" && d.dom != "cdn.discordapp.com" {
				e.st.Dst[a.p.Name+"|"+site(d.dom)] = [2]int32{e.st.Since, e.st.Since}
			}
			if g := countryOf(demoIPs[n%len(demoIPs)]); g != 0 {
				for i := 0; i < 30; i++ {
					t := uint64(0)
					if c, _ := classify(d.dom); c != "" {
						t = uint64(d.up * 900)
					}
					add(e.st.DayDst, now.AddDate(0, 0, -i).Format("2006-01-02"), fmt.Sprintf("%d|%s|%s", g, a.p.Name, d.dom), uint64(d.down*300), uint64(d.up*300), t)
				}
			}
			n++
		}
	}
	e.event("new", "NVIDIA Container se conecta por primera vez", l[4].p.Path)
	for i, d := range []time.Duration{2 * time.Hour, 26 * time.Hour} {
		e.events = append([]Event{{T: now.Add(-d).UnixMilli(), Kind: "new", Text: []string{"Visual Studio Code se conecta por primera vez", "Steam se conecta por primera vez"}[i]}}, e.events...)
	}
	e.mu.Unlock()
	for n := 0; ; n++ {
		ipn := 0
		for _, a := range l {
			id := a.p.Path
			if a.p.Svc != "" {
				id += "|" + a.p.Svc
			}
			e.mu.Lock()
			_, bl := e.st.BlockApps[id]
			bl = bl || e.cut
			e.mu.Unlock()
			for _, d := range a.d {
				ipn++
				ip := demoIPs[(ipn-1)%len(demoIPs)]
				if d.dom == "router.lan" {
					ip = netip.MustParseAddr("192.168.1.1")
				}
				if (n+ipn)%d.every != 0 {
					continue
				}
				e.mu.Lock()
				db := e.domBlocked(d.dom)
				e.mu.Unlock()
				if db {
					e.DNS(a.p, d.dom, []netip.Addr{netip.IPv4Unspecified()})
					continue
				}
				if bl {
					continue
				}
				if n%(d.every*7) == 0 || n < d.every {
					e.DNS(a.p, d.dom, []netip.Addr{ip})
				}
				w := 0.5 + rand.Float64() + 0.5*math.Sin(float64(n)/9+float64(ipn))
				if w < 0.1 {
					w = 0.1
				}
				e.Traffic(a.p, "TCP", ip, 443, me, 50000, uint32(d.up*w), true)
				e.Traffic(a.p, "TCP", ip, 443, me, 50000, uint32(d.down*w), false)
			}
		}
		time.Sleep(time.Second)
	}
}

// Una dirección pública por destino, para que el mapa tenga algo que enseñar.
var demoIPs = func() (l []netip.Addr) {
	for _, s := range []string{"142.250.184.14", "142.250.200.78", "142.250.185.14", "142.251.36.2", "140.82.121.3", "18.66.147.20", "162.159.137.232", "162.159.133.233", "34.120.195.249",
		"146.75.122.248", "35.186.224.25", "20.189.173.10", "20.42.65.92", "152.199.20.80", "8.36.80.217", "155.133.246.35", "23.61.226.10", "20.50.88.235", "13.107.42.18", "40.113.110.67", "13.107.42.12", "192.168.1.1"} {
		l = append(l, netip.MustParseAddr(s))
	}
	return
}()
