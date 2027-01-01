package main

import (
	_ "embed"
	"encoding/binary"
	"net/netip"
	"strings"
	"time"
)

// País de cada IP. Las tablas van dentro del .exe y se consultan sin copiarlas a memoria:
// Windows carga del disco solo los trozos que hacen falta. No se pregunta a nadie por internet.

//go:embed geo/ip4.bin
var ip4bin string

//go:embed geo/ip6.bin
var ip6bin string

//go:embed geo/paises.txt
var countryTxt string

func le(s string, off, n int) (v uint64) {
	for i := n - 1; i >= 0; i-- {
		v = v<<8 | uint64(s[off+i])
	}
	return
}

func countryOf(ip netip.Addr) uint8 {
	ip = ip.Unmap()
	if isLAN(ip) || ip.IsLoopback() || !ip.IsValid() {
		return 0
	}
	b, w, key := ip4bin, 4, uint64(0)
	if ip.Is4() {
		a := ip.As4()
		key = uint64(binary.BigEndian.Uint32(a[:]))
	} else {
		a := ip.As16()
		b, w, key = ip6bin, 8, binary.BigEndian.Uint64(a[:8])
	}
	n := len(b) / (w + 1)
	lo, hi := 0, n
	for lo < hi {
		m := (lo + hi) / 2
		if le(b, m*w, w) <= key {
			lo = m + 1
		} else {
			hi = m
		}
	}
	if lo == 0 {
		return 0
	}
	return b[n*w+lo-1]
}

func countryLine(i uint8) (cc, name string) {
	s := countryTxt
	for ; i > 0; i-- {
		_, s, _ = strings.Cut(s, "\n")
	}
	s, _, _ = strings.Cut(s, "\n")
	cc, name, _ = strings.Cut(s, "\t")
	es, en, _ := strings.Cut(name, "\t")
	if name = es; english.Load() {
		name = en
	}
	return
}

type geoRow struct {
	I    uint8  `json:"i"` // índice en el mapa
	Name string `json:"name"`
	Down uint64 `json:"down"`
	Up   uint64 `json:"up"`
	Trk  uint64 `json:"trk"`
	Apps []pair `json:"apps"`
}

// geo resume el tráfico por país. days = 0: conexiones de esta sesión, con sus aplicaciones.
func (e *Engine) geo(days int) any {
	e.mu.Lock()
	defer e.mu.Unlock()
	m := map[uint8]*geoRow{}
	row := func(i uint8) *geoRow {
		r := m[i]
		if r == nil {
			_, n := countryLine(i)
			r = &geoRow{I: i, Name: n}
			m[i] = r
		}
		return r
	}
	apps := map[uint8]map[string]uint64{}
	for _, f := range e.flows {
		if f.Geo == 0 || f.Down+f.Up == 0 {
			continue
		}
		a := apps[f.Geo]
		if a == nil {
			a = map[string]uint64{}
			apps[f.Geo] = a
		}
		a[e.apps[f.App].Name] += f.Down + f.Up
	}
	now := time.Now()
	for d := 0; d < days; d++ {
		for cc, s := range e.st.DayGeo[now.AddDate(0, 0, -d).Format("2006-01-02")] {
			r := row(cc)
			r.Down += s.Down
			r.Up += s.Up
			r.Trk += s.Trk
		}
	}
	l := make([]*geoRow, 0, len(m))
	for i, r := range m {
		r.Apps = top(apps[i], 6, "")
		l = append(l, r)
	}
	return l
}
