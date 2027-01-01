package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"
)

// Las pruebas comparan textos en español, sea cual sea el idioma del equipo.
func TestMain(m *testing.M) {
	windowsEnglish = func() bool { return false }
	os.Exit(m.Run())
}

func inEnglish(t *testing.T) {
	english.Store(true)
	t.Cleanup(func() { english.Store(false) })
}

// Cada texto marcado en el código tiene traducción con los mismos huecos, y no sobra ninguna.
func TestAllTranslated(t *testing.T) {
	need, all := map[string]bool{}, map[string]bool{}
	fs, _ := os.ReadDir(".")
	for _, f := range fs {
		if !strings.HasSuffix(f.Name(), ".go") || strings.HasSuffix(f.Name(), "_test.go") || f.Name() == "idioma.go" {
			continue
		}
		p, err := parser.ParseFile(token.NewFileSet(), f.Name(), nil, 0)
		if err != nil {
			t.Fatal(err)
		}
		ast.Inspect(p, func(n ast.Node) bool {
			if l, ok := n.(*ast.BasicLit); ok && l.Kind == token.STRING {
				s, _ := strconv.Unquote(l.Value)
				all[s] = true
			}
			if c, ok := n.(*ast.CallExpr); ok && len(c.Args) > 0 {
				if i, ok := c.Fun.(*ast.Ident); ok && (i.Name == "tr" || i.Name == "trf" || i.Name == "errT") {
					if l, ok := c.Args[0].(*ast.BasicLit); ok {
						s, _ := strconv.Unquote(l.Value)
						need[s] = true
					}
				}
			}
			return true
		})
	}
	for _, s := range sideEffects {
		need[s] = true
	}
	for _, p := range prots {
		need[p.title], need[p.desc] = true, true
		if p.note != "" {
			need[p.note] = true
		}
	}
	for _, s := range append([]string{newAppTitle, "Servicio %s", "Sistema de Windows", "Proceso desconocido", "Dominios bloqueados", "Bloqueos del Firewall"}, evFormats...) {
		need[s] = true
	}
	for s := range need {
		if _, ok := en[s]; !ok {
			t.Error("sin traducir:", s)
		}
	}
	verb := regexp.MustCompile("%[a-z]")
	for es, s := range en {
		if !need[es] {
			t.Error("ya no se usa:", es)
		}
		if !slices.Equal(verb.FindAllString(es, -1), verb.FindAllString(s, -1)) {
			t.Error("huecos distintos:", es)
		}
	}
}

// Lo ya guardado en español se ve en inglés, y lo que se guarda no cambia.
func TestEnglishText(t *testing.T) {
	inEnglish(t)
	for es, want := range map[string]string{
		"Servicio DiagTrack se conecta por primera vez":                               "DiagTrack service connected for the first time",
		"Has bloqueado la telemetría de NVIDIA":                                       "You blocked NVIDIA telemetry",
		"Has bloqueado Servicio A, B":                                                 "You blocked A, B service",
		"Se han desactivado protecciones: Telemetría de Windows, Informes de errores": "Protections turned off: Windows telemetry, Error reports",
		"Spotify desbloqueado durante 10 minutos":                                     "Spotify unblocked for 10 minutes",
		"a.com bloqueado":      "a.com blocked",
		"IP 1.2.3.4 bloqueada": "IP 1.2.3.4 blocked",
		"otra cosa":            "otra cosa",
	} {
		if got := evText(es); got != want {
			t.Errorf("%q = %q, quería %q", es, got, want)
		}
	}
	if s := size(1_500_000); s != "1.5 MB" {
		t.Error(s)
	}
	if s := dayMonth(time.Date(2027, 1, 5, 0, 0, 0, 0, time.UTC)); s != "Jan 5" {
		t.Error(s)
	}
	e := eng4(t)
	e.app(Proc{Name: "Servicio X", Path: `C:\\x.exe`, Svc: "X"})
	if err := e.BlockApp(`C:\\x.exe|X`, true); err != nil {
		t.Fatal(err)
	}
	if n := e.st.BlockApps[`C:\\x.exe|X`]; n != "Servicio X" || !strings.HasPrefix(e.events[len(e.events)-1].Text, "Has bloqueado") {
		t.Error("lo guardado no debe traducirse", n)
	}
	for _, i := range []uint8{1, 50, 200} {
		if _, n := countryLine(i); n == "" || strings.Contains(n, "\t") {
			t.Error("país", i, n)
		}
	}
}

func TestChooseLanguage(t *testing.T) {
	defer english.Store(false)
	e := eng4(t)
	eng = e
	windowsEnglish = func() bool { return true }
	defer func() { windowsEnglish = func() bool { return false } }()
	for l, want := range map[string]bool{"en": true, "es": false, "": true} {
		if _, err := api("setting", req{ID: "lang", Value: l}); err != nil || english.Load() != want || e.st.Lang != l {
			t.Error(l, err)
		}
	}
	// Elegido español en un Windows en inglés: se recuerda al volver a abrir.
	api("setting", req{ID: "lang", Value: "es"})
	english.Store(true)
	if _, err := newEngine(e.dir); err != nil || english.Load() {
		t.Error("no recuerda el idioma", err)
	}
}
