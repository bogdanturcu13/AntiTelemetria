package main

import "C"

import (
	"os"
	"path/filepath"
	"strings"
)

// Órdenes del instalador. Se ejecutan sin ventana y terminan: no arrancan la vigilancia.

//export at_cli
func at_cli(cmd *C.char) *C.char {
	if err := cli(C.GoString(cmd)); err != "" {
		return C.CString(err)
	}
	return C.CString("")
}

func cli(cmd string) string {
	setLang("")
	if !isAdmin() {
		return tr("Hacen falta permisos de administrador.")
	}
	closeOthers()
	if cmd == "--cerrar" {
		return ""
	}
	dir := dataDir()
	if err := moveData(dir, oldDataDir()); err != nil {
		return err.Error()
	}
	e, err := newEngine(dir)
	if err != nil {
		return trf("No se puede abrir la configuración: %s", err)
	}
	eng = e
	errs := e.rename()
	switch cmd {
	case "--migrar": // al instalar encima de AntiTelemetria
		return strings.Join(errs, "; ")
	case "--arranque":
		_, err = api("setting", req{ID: "autostart", On: true})
		if err != nil {
			return err.Error()
		}
		return ""
	case "--desinstalar": // deja Windows como estaba
		errs = append(errs, e.RevertAll()...)
	}
	setAutostart(false) // falla si no estaba puesto
	e.mu.Lock()
	e.st.Autostart = false
	err = e.save()
	e.mu.Unlock()
	if err != nil {
		errs = append(errs, err.Error())
	}
	if cmd == "--desinstalar" && len(errs) == 0 {
		// Con todo deshecho, las copias de seguridad ya no hacen falta.
		if err := os.RemoveAll(dir); err != nil {
			errs = append(errs, err.Error())
		}
		os.Remove(filepath.Dir(dir)) // solo si queda vacía
	}
	return strings.Join(errs, "; ")
}
