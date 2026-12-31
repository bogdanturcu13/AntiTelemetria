package main

import (
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
)

func TestVersion(t *testing.T) {
	for f, s := range map[string]string{"../Cargo.toml": `version = "` + version + `"`, "../recursos/app.rc": `"FileVersion", "` + version + `"`} {
		if b, err := os.ReadFile(f); err != nil || !strings.Contains(string(b), s) {
			t.Error(f, "no tiene la versión", version, err)
		}
	}
	for _, c := range []struct {
		a, b string
		want bool
	}{{"1.1.0", "1.0.9", true}, {"1.10.0", "1.9.0", true}, {"1.0.1", "1.0.1", false}, {"1.0.0", "1.0.1", false}, {"2.0.0", "", true}} {
		if newer(c.a, c.b) != c.want {
			t.Error(c)
		}
	}
}

func TestUpdate(t *testing.T) {
	old := releases
	defer func() { releases = old }()
	loc := ""
	s := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if loc != "" {
			w.Header().Set("Location", loc)
			w.WriteHeader(302)
		}
	}))
	defer s.Close()
	releases = s.URL + "/x/releases"
	e := eng4(t)
	for _, c := range []struct {
		loc, want string
		ok        bool
	}{{"/x/releases/tag/v99.0.1", "99.0.1", true}, {"/x/releases/tag/v" + version, "", true}, {"/x/releases/tag/v1.0.0", "", true},
		{"/x/releases", "", false}, {"/x/releases/tag/v99.0.1&calc", "", false}, {"", "", false}} {
		e.latest, loc = "", c.loc
		if err := e.checkUpdate(); (err == nil) != c.ok || e.latest != c.want {
			t.Error(c, e.latest, err)
		}
	}
	// El aviso de Windows sale una sola vez por versión.
	for len(e.notices) > 0 {
		<-e.notices
	}
	e.latest, loc = "", "/x/releases/tag/v99.0.1"
	e.checkUpdate()
	e.checkUpdate()
	if len(e.notices) != 1 {
		t.Error("avisos:", len(e.notices))
	}
}
