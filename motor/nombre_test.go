package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestOldHosts(t *testing.T) {
	old := "127.0.0.1 a\r\n" + "\r\n" + oldStart + "\r\n0.0.0.0 b.com\r\n" + oldEnd + "\r\nfin\r\n"
	s, err := rewriteHosts(old, []string{"b.com"})
	if err != nil || strings.Contains(s, oldName) || strings.Count(s, "0.0.0.0 b.com") != 1 || !strings.Contains(s, "127.0.0.1 a") || !strings.Contains(s, "fin") {
		t.Fatalf("%q %v", s, err)
	}
	if s, err = rewriteHosts(s, nil); err != nil || strings.Contains(s, "b.com") {
		t.Fatalf("%q %v", s, err)
	}
}

func TestMoveData(t *testing.T) {
	d := t.TempDir()
	old, dir := filepath.Join(d, oldName, "app"), filepath.Join(d, appName, "app")
	if err := moveData(dir, old); err != nil { // quien empieza de cero no tiene nada que traer
		t.Fatal(err)
	}
	put := func(p, s string) {
		if err := os.MkdirAll(filepath.Dir(p), 0755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(p, []byte(s), 0644); err != nil {
			t.Fatal(err)
		}
	}
	put(filepath.Join(old, "estado.json"), `{"blockDoms":{"b.com":true}}`)
	if err := moveData(dir, old); err != nil {
		t.Fatal(err)
	}
	if e, err := newEngine(dir); err != nil || !e.st.BlockDoms["b.com"] {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Dir(old)); err == nil {
		t.Fatal("queda la carpeta anterior")
	}
	// Si ya hay ajustes nuevos, no se pisan.
	put(filepath.Join(old, "estado.json"), `{}`)
	if err := moveData(dir, old); err != nil {
		t.Fatal(err)
	}
	if e, _ := newEngine(dir); !e.st.BlockDoms["b.com"] {
		t.Fatal("se han pisado los ajustes")
	}
}
