package main

import "C"

import (
	"os"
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
	if !isAdmin() {
		return "Hacen falta permisos de administrador."
	}
	closeOthers()
	if cmd == "--cerrar" {
		return ""
	}
	dir := dataDir()
	e, err := newEngine(dir)
	if err != nil {
		return "No se puede abrir la configuración: " + err.Error()
	}
	eng = e
	var errs []string
	switch cmd {
	case "--arranque":
		_, err = api("setting", req{ID: "autostart", On: true})
		if err != nil {
			return err.Error()
		}
		return ""
	case "--desinstalar": // deja Windows como estaba
		errs = e.RevertAll()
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
	}
	return strings.Join(errs, "; ")
}
