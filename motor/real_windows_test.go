package main

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"
)

// Pruebas contra un Windows de verdad: cambian el Firewall, servicios, tareas y registro,
// y lo dejan todo como estaba. Solo se ejecutan con AT_REAL=1, en una máquina desechable.
func realMachine(t *testing.T) {
	if os.Getenv("AT_REAL") != "1" {
		t.Skip("necesita AT_REAL=1 y permisos de administrador")
	}
	if !isAdmin() {
		t.Fatal("hacen falta permisos de administrador")
	}
}

func curl(url string) error {
	c := exec.Command(filepath.Join(os.Getenv("SystemRoot"), "System32", "curl.exe"), "-sS", "-m", "8", "-o", "NUL", url)
	b, err := c.CombinedOutput()
	if err != nil {
		return &os.PathError{Op: "curl", Path: strings.TrimSpace(string(b)), Err: err}
	}
	return nil
}

func TestRealTraffic(t *testing.T) {
	realMachine(t)
	e, err := newEngine(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	e.refreshLocal()
	startCapture(e)
	defer stopTrace()
	id := ""
	for i := 0; i < 15 && id == ""; i++ {
		if err := curl("https://example.com/"); err != nil {
			t.Fatal(err)
		}
		time.Sleep(2 * time.Second)
		e.tick(time.Now())
		e.mu.Lock()
		for _, f := range e.flows {
			if a := e.apps[f.App]; strings.EqualFold(filepath.Base(a.Path), "curl.exe") && f.Dom == "example.com" && f.Port == 443 && f.Down > 1000 && f.Up > 100 {
				id = f.App
				t.Logf("%s: %+v", a.Name, f)
			}
		}
		e.mu.Unlock()
	}
	if id == "" {
		e.mu.Lock()
		defer e.mu.Unlock()
		for _, f := range e.flows {
			t.Logf("%+v", *f)
		}
		t.Fatal("la captura no ve el tráfico de curl. Aviso: ", e.capErr)
	}

	step := func(what string, err error, blocked bool) {
		t.Helper()
		if err != nil {
			t.Fatal(what, ": ", err)
		}
		if err := curl("https://example.com/"); (err != nil) != blocked {
			t.Fatalf("%s: bloqueado debería ser %v, pero curl responde %v", what, blocked, err)
		}
	}
	defer e.RevertAll()
	step("bloquear aplicación", e.BlockApp(id, true), true)
	step("permitir un rato", e.allowFor("app", id, time.Hour), false)
	e.endTemps(true)
	step("volver a bloquear", nil, true)
	step("permitir aplicación", e.BlockApp(id, false), false)
	step("bloquear dominio", e.BlockDomain("example.com", true), true)
	step("permitir dominio", e.BlockDomain("example.com", false), false)
	step("cortar internet", e.Cut(true), true)
	if err := e.Cut(false); err != nil {
		t.Fatal("restablecer internet: ", err)
	}
	// Windows puede tardar unos segundos en volver a preguntar al DNS que no respondía.
	t0 := time.Now()
	for err = curl("https://example.com/"); err != nil && time.Since(t0) < 20*time.Second; err = curl("https://example.com/") {
		time.Sleep(time.Second)
	}
	if err != nil {
		t.Fatal("restablecer internet: ", err)
	}
	t.Logf("internet vuelve en %.1f s", time.Since(t0).Seconds())
}

func TestRealProtect(t *testing.T) {
	realMachine(t)
	e, err := newEngine(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	snap := func(id string) (b protBak) {
		j, err := protectBackup(id)
		if err != nil {
			t.Fatal(id, err)
		}
		if err := json.Unmarshal(j, &b); err != nil {
			t.Fatal(err)
		}
		for k, s := range b.Svcs {
			s.Running = false // el servicio puede tardar en arrancar
			b.Svcs[k] = s
		}
		return
	}
	for _, p := range prots {
		before := snap(p.id)
		if err := e.Protect(p.id, true); err != nil {
			t.Errorf("%s: aplicar: %v", p.id, err)
		}
		if bad := protectCheck(p.id); len(bad) != 0 {
			t.Errorf("%s: sin aplicar: %v", p.id, bad)
		}
		if err := e.Protect(p.id, false); err != nil {
			t.Errorf("%s: deshacer: %v", p.id, err)
		}
		if after := snap(p.id); !reflect.DeepEqual(before, after) {
			t.Errorf("%s: no queda como estaba:\n%+v\n%+v", p.id, before, after)
		}
	}
}

// Pregunta de verdad a GitHub.
func TestRealUpdate(t *testing.T) {
	if os.Getenv("AT_REAL") == "" {
		t.Skip()
	}
	v, err := lastVersion()
	if err != nil || newer("1.0.1", v) {
		t.Fatal(v, err)
	}
}
