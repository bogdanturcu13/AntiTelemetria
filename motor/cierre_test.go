package main

import (
	"os"
	"path/filepath"
	"testing"
)

// Quien viene de una versión anterior tiene guardado "background": false sin haberlo elegido.
func TestSigueAlCerrar(t *testing.T) {
	dir := t.TempDir()
	probe, err := newEngine(dir)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Clean(probe.file()), []byte(`{"background":false,"autoFix":true}`), 0600); err != nil {
		t.Fatal(err)
	}
	e, err := newEngine(dir)
	if err != nil {
		t.Fatal(err)
	}
	old := eng
	eng = e
	defer func() { eng = old }()
	if e.st.CloseQuits || !e.st.AutoFix {
		t.Fatal("al actualizar debe quedarse en segundo plano y conservar el resto")
	}
	text := func() string {
		v, err := api("closed", req{})
		if err != nil {
			t.Fatal(err)
		}
		return v.(map[string]string)["text"]
	}
	if text() == "" || text() != "" {
		t.Fatal("el aviso sale solo la primera vez")
	}
	if _, err := api("setting", req{ID: "background", On: false}); err != nil {
		t.Fatal(err)
	}
	if e, _ = newEngine(dir); !e.st.CloseQuits || !e.st.CloseTold {
		t.Fatal("no se ha guardado la elección")
	}
}
