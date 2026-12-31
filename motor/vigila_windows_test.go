package main

import (
	"encoding/json"
	"strings"
	"testing"
)

// En un registro de Windows real (o Wine): aplicar, romper, detectar, reparar y deshacer.
func TestWatch(t *testing.T) {
	e, err := newEngine(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	k := `Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo`
	orig := raw(1)
	if err := regSet("HKCU", k, "Enabled", orig); err != nil {
		t.Fatal(err)
	}
	if err := e.Protect("ads", true); err != nil {
		t.Fatal(err)
	}
	if d := e.check(false); len(d) != 0 {
		t.Fatal("recién aplicado y ya detecta cambios", d)
	}
	bak := string(e.st.Protect["ads"])
	regSet("HKCU", k, "Enabled", raw(1)) // «actualización» que lo revierte
	regSet("HKCU", `Software\Microsoft\Siuf\Rules`, "NumberOfSIUFInPeriod", rawVal{})
	d := e.check(true)
	if len(d) != 1 || len(d[0].Items) != 2 || !strings.Contains(d[0].Items[0], "Enabled") {
		t.Fatalf("%+v", d)
	}
	if len(e.notices) != 1 {
		t.Fatal("no avisa")
	}
	e.check(true)
	if len(e.notices) != 1 {
		t.Fatal("repite el aviso")
	}
	if err := e.repair(); err != nil || len(e.drift) != 0 {
		t.Fatal(err, e.drift)
	}
	if v, _ := regGet("HKCU", k, "Enabled"); dword(v) != 0 {
		t.Fatal("no lo ha vuelto a aplicar")
	}
	if string(e.st.Protect["ads"]) != bak {
		t.Fatal("ha pisado la copia de seguridad")
	}
	// Automático
	e.st.AutoFix = true
	regSet("HKCU", k, "Enabled", raw(1))
	e.check(true)
	if v, _ := regGet("HKCU", k, "Enabled"); dword(v) != 0 {
		t.Fatal("no se repara solo")
	}
	if err := e.Protect("ads", false); err != nil {
		t.Fatal(err)
	}
	if v, _ := regGet("HKCU", k, "Enabled"); dword(v) != 1 {
		t.Fatal("no restaura el valor original")
	}
	// hosts
	if err := e.blockDomains([]string{"a.ejemplo.com", "x.microsoft.com"}, "t"); err != nil {
		t.Fatal(err)
	}
	if !e.hostsOK() || e.st.BlockDoms["x.microsoft.com"] {
		t.Fatal("hosts")
	}
	e.st.BlockDoms["b.ejemplo.com"] = true
	if e.hostsOK() {
		t.Fatal("no detecta que falta un dominio")
	}
	if d := e.check(false); len(d) != 1 || d[0].ID != "hosts" {
		t.Fatal(d)
	}
	if err := e.repair(); err != nil || !e.hostsOK() {
		t.Fatal(err)
	}
	b, _ := json.Marshal(e.RevertAll())
	if string(b) != "null" {
		t.Fatal(string(b))
	}
}
