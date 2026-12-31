package main

import (
	"fmt"
	"net/http"
	"regexp"
	"strconv"
	"strings"
	"time"
)

// Avisa de que hay una versión nueva. No descarga ni instala nada: el programa
// funciona como administrador y no debe ejecutar por su cuenta algo bajado de internet.

const version = "1.1.0"

var (
	releases   = "https://github.com/bogdanturcu13/AntiTelemetria/releases"
	tagRe      = regexp.MustCompile(`/releases/tag/v(\d{1,4}\.\d{1,4}\.\d{1,4})$`)
	updateHTTP = &http.Client{Timeout: 15 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
)

// newer dice si la versión a es posterior a la b.
func newer(a, b string) bool {
	x, y := strings.Split(a, "."), strings.Split(b, ".")
	for i := range x {
		n, _ := strconv.Atoi(x[i])
		m := 0
		if i < len(y) {
			m, _ = strconv.Atoi(y[i])
		}
		if n != m {
			return n > m
		}
	}
	return false
}

// lastVersion pregunta a GitHub cuál es la última. La dirección «latest» redirige a la de esa versión.
func lastVersion() (string, error) {
	r, err := http.NewRequest("HEAD", releases+"/latest", nil)
	if err != nil {
		return "", err
	}
	r.Header.Set("User-Agent", "AntiTelemetria")
	res, err := updateHTTP.Do(r)
	if err != nil {
		return "", fmt.Errorf("no se ha podido conectar con GitHub")
	}
	res.Body.Close()
	m := tagRe.FindStringSubmatch(res.Header.Get("Location"))
	if m == nil {
		return "", fmt.Errorf("GitHub no ha indicado cuál es la última versión")
	}
	return m[1], nil
}

func (e *Engine) checkUpdate() error {
	v, err := lastVersion()
	if err != nil {
		return err
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	if !newer(v, version) {
		e.latest = ""
		return nil
	}
	if v != e.latest {
		e.latest = v
		e.notify("Versión "+v+" disponible", "Abre AntiTelemetria para descargarla.")
	}
	return nil
}

// updates mira si hay versión nueva poco después de abrir y luego una vez al día.
func (e *Engine) updates() {
	for d := 20 * time.Second; ; d = 24 * time.Hour {
		time.Sleep(d)
		e.mu.Lock()
		off := e.st.NoUpdates
		e.mu.Unlock()
		if !off {
			e.checkUpdate()
		}
	}
}

func (e *Engine) openUpdate() error {
	e.mu.Lock()
	v := e.latest
	e.mu.Unlock()
	if v == "" {
		return fmt.Errorf("no hay ninguna versión nueva")
	}
	return openURL(releases + "/tag/v" + v)
}

// refreshAutostart pone al día la copia que arranca con Windows cuando se abre una versión posterior.
func (e *Engine) refreshAutostart() {
	e.mu.Lock()
	need := e.st.Autostart && newer(version, e.st.AutoVer)
	e.mu.Unlock()
	if !need || setAutostart(true) != nil {
		return
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	e.st.AutoVer = version
	e.save()
}
