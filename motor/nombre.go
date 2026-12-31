package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// Hasta la 1.3 el programa se llamaba AntiTelemetria. Quien lo tenía conserva sus ajustes, sus
// bloqueos y las copias para deshacer los cambios.
const appName, oldName = "Chivato", "AntiTelemetria"

const oldStart, oldEnd = "# >>> AntiTelemetria app >>>", "# <<< AntiTelemetria app <<<"

func oldRule(name string) string { return oldName + strings.TrimPrefix(name, appName) }

// moveData lleva los datos a la carpeta nueva. Si no puede, no se debe seguir: sin ellos no se
// podría deshacer lo que ya está cambiado en Windows.
func moveData(dir, old string) error {
	if _, err := os.Stat(old); err != nil {
		return nil
	}
	if _, err := os.Stat(dir); err == nil {
		// La carpeta nueva puede existir vacía, pero nunca se pisa una configuración.
		if l, err := os.ReadDir(dir); err != nil || len(l) > 0 {
			return nil
		}
		if err := os.Remove(dir); err != nil {
			return err
		}
	}
	err := os.MkdirAll(filepath.Dir(dir), 0755)
	if err == nil {
		err = os.Rename(old, dir)
	}
	if err != nil {
		return fmt.Errorf("No se han podido traer los ajustes de AntiTelemetria: %w", err)
	}
	os.Remove(filepath.Dir(old)) // solo si queda vacía
	return nil
}

// rename pone el nombre nuevo a las reglas del Firewall, el bloque del archivo hosts y la tarea de
// inicio. Cada regla nueva se crea antes de quitar la anterior, para que nada quede sin bloquear.
// Lo que falle se vuelve a intentar al abrir el programa.
func (e *Engine) rename() (errs []string) {
	e.ruleMu.Lock()
	defer e.ruleMu.Unlock()
	e.mu.Lock()
	defer e.mu.Unlock()
	if e.st.Renamed {
		return nil
	}
	swap := func(name string, add func() error) {
		old := oldRule(name)
		if !fwExists(old) {
			return
		}
		if add != nil {
			if err := add(); err != nil {
				errs = append(errs, err.Error())
				return
			}
		}
		if err := fwAll(old, false); err != nil {
			errs = append(errs, err.Error())
		}
	}
	swap(ruleName("corte", "todo"), nil)
	for id := range e.st.BlockApps {
		n := ruleName("app", id)
		path, svc, _ := strings.Cut(id, "|")
		swap(n, func() error { return fwApp(n, path, svc, true) })
	}
	for ip := range e.st.BlockIPs {
		n := ruleName("ip", ip)
		swap(n, func() error { return fwIP(n, ip, true) })
	}
	for i := range prots {
		for _, r := range prots[i].rules() {
			var add func() error
			if _, on := e.st.Protect[prots[i].id]; on {
				add = func() error { return fwApp(r.name, r.path, r.svc, true) }
			}
			swap(r.name, add)
		}
	}
	if err := e.writeHosts(); err != nil {
		errs = append(errs, err.Error())
	}
	// Una tarea antigua no bloquea nada: si no se puede quitar, se reintenta sin dar error.
	task := renameAutostart(e.st.Autostart)
	if task == nil && e.st.Autostart {
		e.st.AutoVer = version
	}
	e.st.Renamed = len(errs) == 0 && task == nil
	if err := e.save(); err != nil {
		errs = append(errs, err.Error())
	}
	return
}

type protRule struct{ name, path, svc string }

// rules son las reglas del Firewall de una protección.
func (p *prot) rules() (l []protRule) {
	sys := filepath.Join(os.Getenv("SystemRoot"), "System32")
	if p.fwSvc != "" {
		l = append(l, protRule{ruleName("protección", p.fwSvc), filepath.Join(sys, "svchost.exe"), p.fwSvc})
	}
	for _, x := range p.exes {
		l = append(l, protRule{ruleName("protección", x), filepath.Join(sys, x), ""})
	}
	return
}
