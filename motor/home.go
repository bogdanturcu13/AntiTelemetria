package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/netip"
	"net/url"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"
)

// Red de casa: lee el registro de AdGuard Home, que es quien ve las consultas de todos los aparatos.

var homeHTTP = &http.Client{Timeout: 8 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}

func (e *Engine) homeCall(base, user, pass, method, path string, in, out any) error {
	var rd io.Reader
	if in != nil {
		b, _ := json.Marshal(in)
		rd = bytes.NewReader(b)
	}
	r, err := http.NewRequest(method, base+"/control/"+path, rd)
	if err != nil {
		return err
	}
	r.SetBasicAuth(user, pass)
	r.Header.Set("Content-Type", "application/json")
	res, err := homeHTTP.Do(r)
	if err != nil {
		return fmt.Errorf("AdGuard Home no responde en %s", base)
	}
	defer res.Body.Close()
	switch {
	case res.StatusCode == 401 || res.StatusCode == 403:
		return fmt.Errorf("AdGuard Home rechaza el usuario o la contraseña")
	case res.StatusCode != 200:
		return fmt.Errorf("en %s no parece haber un AdGuard Home (código %d)", base, res.StatusCode)
	}
	if out != nil {
		if err := json.NewDecoder(io.LimitReader(res.Body, 32<<20)).Decode(out); err != nil {
			return fmt.Errorf("respuesta inesperada de AdGuard Home")
		}
	}
	return nil
}

func (e *Engine) homeCreds() (string, string, string, error) {
	e.mu.Lock()
	u, n, p := e.st.HomeURL, e.st.HomeUser, e.st.HomePass
	e.mu.Unlock()
	b, err := unseal(p)
	return u, n, string(b), err
}

func (e *Engine) homeConnect(u, user, pass string) error {
	u = strings.TrimRight(strings.TrimSpace(u), "/")
	if !strings.Contains(u, "://") {
		u = "http://" + u
	}
	p, err := url.Parse(u)
	if err != nil || p.Host == "" || (p.Scheme != "http" && p.Scheme != "https") {
		return fmt.Errorf("la dirección no es válida; escribe algo como 192.168.1.5:3000")
	}
	u = p.Scheme + "://" + p.Host
	var st struct {
		Version string `json:"version"`
	}
	if err := e.homeCall(u, user, pass, "GET", "status", nil, &st); err != nil {
		return err
	}
	if st.Version == "" {
		return fmt.Errorf("en %s no parece haber un AdGuard Home", u)
	}
	enc, err := seal([]byte(pass))
	if err != nil {
		return err
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	e.st.HomeURL, e.st.HomeUser, e.st.HomePass = u, user, enc
	return e.save()
}

func (e *Engine) homeForget() error {
	e.mu.Lock()
	defer e.mu.Unlock()
	e.st.HomeURL, e.st.HomeUser, e.st.HomePass = "", "", nil
	return e.save()
}

type homeDom struct {
	Dom     string `json:"dom"`
	Cat     string `json:"cat"`
	Owner   string `json:"owner"`
	N       int    `json:"n"`
	Cut     int    `json:"cut"`
	Last    string `json:"last"`
	Blocked bool   `json:"blocked"`
}
type homeDev struct {
	IP   string     `json:"ip"`
	Name string     `json:"name"`
	N    int        `json:"n"`
	Trk  int        `json:"trk"`
	Cut  int        `json:"cut"`
	Doms []*homeDom `json:"doms"`
	m    map[string]*homeDom
}

func homeRule(client, dom string) string { return "||" + dom + "^$client='" + client + "'" }

type filterStatus struct {
	Rules []string `json:"user_rules"`
}

func (e *Engine) homeData() (any, error) {
	u, user, pass, err := e.homeCreds()
	if u == "" {
		return map[string]any{"connected": false}, nil
	}
	if err != nil {
		return nil, fmt.Errorf("no se puede leer la contraseña guardada; vuelve a conectar")
	}
	var q struct {
		Data []struct {
			Question   struct{ Name string } `json:"question"`
			Client     string                `json:"client"`
			ClientInfo struct{ Name string } `json:"client_info"`
			Reason     string                `json:"reason"`
			Time       string                `json:"time"`
		} `json:"data"`
	}
	if err := e.homeCall(u, user, pass, "GET", "querylog?limit=3000", nil, &q); err != nil {
		return nil, err
	}
	var fs filterStatus
	if err := e.homeCall(u, user, pass, "GET", "filtering/status", nil, &fs); err != nil {
		return nil, err
	}
	rules := map[string]bool{}
	for _, r := range fs.Rules {
		rules[r] = true
	}
	devs := map[string]*homeDev{}
	for _, x := range q.Data {
		name := strings.ToLower(strings.TrimSuffix(x.Question.Name, "."))
		d := devs[x.Client]
		if d == nil {
			d = &homeDev{IP: x.Client, Name: x.ClientInfo.Name, m: map[string]*homeDom{}}
			devs[x.Client] = d
		}
		o := d.m[name]
		if o == nil {
			c, ow := classify(name)
			o = &homeDom{Dom: name, Cat: c, Owner: ow, Last: x.Time, Blocked: rules[homeRule(x.Client, name)]}
			d.m[name] = o
			d.Doms = append(d.Doms, o)
		}
		d.N++
		o.N++
		if o.Cat != "" {
			d.Trk++
		}
		if strings.HasPrefix(x.Reason, "Filtered") {
			d.Cut++
			o.Cut++
		}
	}
	l := []*homeDev{}
	for _, d := range devs {
		sort.Slice(d.Doms, func(i, j int) bool { return d.Doms[i].N > d.Doms[j].N })
		if len(d.Doms) > 200 {
			d.Doms = d.Doms[:200]
		}
		l = append(l, d)
	}
	sort.Slice(l, func(i, j int) bool { return l[i].N > l[j].N })
	return map[string]any{"connected": true, "url": u, "devices": l, "queries": len(q.Data)}, nil
}

func (e *Engine) homeBlock(client, dom string, on bool) error {
	if _, err := netip.ParseAddr(client); err != nil {
		return fmt.Errorf("aparato no válido")
	}
	if !domRe.MatchString(dom) {
		return fmt.Errorf("dominio no válido")
	}
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	u, user, pass, err := e.homeCreds()
	if err != nil || u == "" {
		return fmt.Errorf("no hay conexión con AdGuard Home")
	}
	var fs filterStatus
	if err := e.homeCall(u, user, pass, "GET", "filtering/status", nil, &fs); err != nil {
		return err
	}
	rule, out := homeRule(client, dom), []string{}
	for _, r := range fs.Rules {
		if r != rule {
			out = append(out, r)
		}
	}
	if on {
		out = append(out, rule)
	}
	return e.homeCall(u, user, pass, "POST", "filtering/set_rules", map[string]any{"rules": out}, nil)
}

// ---------- Aparatos en la red local ----------

type lanDev struct {
	IP   string `json:"ip"`
	MAC  string `json:"mac"`
	Name string `json:"name"`
}

var arpRe = regexp.MustCompile(`(\d+\.\d+\.\d+\.\d+)\s+((?:[0-9a-fA-F]{2}[-:]){5}[0-9a-fA-F]{2})`)

func (e *Engine) lanScan() (any, error) {
	if e.demo {
		return []lanDev{{"192.168.1.1", "a4:91:b1:00:11:22", "router.lan"}, {"192.168.1.34", "8c:79:f5:10:20:30", "Samsung-TV"}, {"192.168.1.41", "3e:12:9a:44:55:66", ""}}, nil
	}
	// Un datagrama vacío a cada dirección de la subred obliga a Windows a averiguar quién responde.
	as, _ := net.InterfaceAddrs()
	n := 0
	for _, a := range as {
		p, err := netip.ParsePrefix(a.String())
		if err != nil || !p.Addr().Is4() || !p.Addr().IsPrivate() || p.Bits() < 22 || n > 3 {
			continue
		}
		n++
		for ip := p.Masked().Addr().Next(); p.Contains(ip); ip = ip.Next() {
			if c, err := net.Dial("udp4", ip.String()+":9"); err == nil {
				c.Write([]byte{0})
				c.Close()
			}
		}
	}
	time.Sleep(2500 * time.Millisecond)
	out, err := arpTable()
	if err != nil {
		return nil, err
	}
	l := []lanDev{}
	seen := map[string]bool{}
	for _, m := range arpRe.FindAllStringSubmatch(out, -1) {
		ip, _ := netip.ParseAddr(m[1])
		mac := strings.ToLower(strings.ReplaceAll(m[2], "-", ":"))
		if ip.IsMulticast() || mac == "ff:ff:ff:ff:ff:ff" || mac == "00:00:00:00:00:00" || seen[m[1]] {
			continue
		}
		seen[m[1]] = true
		l = append(l, lanDev{IP: m[1], MAC: mac})
	}
	var wg sync.WaitGroup
	for i := range l {
		wg.Add(1)
		go func() {
			defer wg.Done()
			ctx, c := context.WithTimeout(context.Background(), 3*time.Second)
			defer c()
			if n, err := net.DefaultResolver.LookupAddr(ctx, l[i].IP); err == nil && len(n) > 0 {
				l[i].Name = strings.TrimSuffix(n[0], ".")
			}
		}()
	}
	wg.Wait()
	sort.Slice(l, func(i, j int) bool {
		a, _ := netip.ParseAddr(l[i].IP)
		b, _ := netip.ParseAddr(l[j].IP)
		return a.Less(b)
	})
	return l, nil
}
