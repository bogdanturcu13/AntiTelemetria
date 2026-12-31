package main

import (
	"encoding/json"
	"strings"
	"testing"
	"time"
)

// Ninguna respuesta puede llevar listas null: la ventana las rechazaría enteras.
func TestNoNulls(t *testing.T) {
	for _, full := range []bool{false, true} {
		e := eng4(t)
		eng = e
		if full {
			go e.runDemo()
			time.Sleep(2500 * time.Millisecond)
			e.tick(time.Now())
			e.Protect("win", true)
			demoDrift = true
			e.check(false)
		}
		for _, n := range []string{"snap", "hist", "flows", "domains", "week", "history", "protect", "geo", "advice", "home", "lan", "icon", "country"} {
			v, err := api(n, req{Days: 7, N: 1})
			if err != nil {
				t.Fatal(n, err)
			}
			b, _ := json.Marshal(v)
			s := string(b)
			if strings.Contains(s, "null") {
				i := strings.Index(s, "null")
				t.Errorf("%s (datos=%v): %s", n, full, s[max(0, i-60):i+4])
			}
		}
	}
}
