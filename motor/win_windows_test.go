package main

import (
	"net"
	"net/netip"
	"os"
	"path/filepath"
	"testing"
	"time"
	"unsafe"
)

func TestStructs(t *testing.T) {
	var l logFile
	var r eventRecord
	var p traceProps
	if unsafe.Sizeof(l) != 448 || unsafe.Offsetof(l.cb) != 424 || unsafe.Sizeof(r) != 112 || unsafe.Offsetof(r.data) != 96 || unsafe.Offsetof(r.id) != 40 || unsafe.Offsetof(p.names) != 120 {
		t.Fatal(unsafe.Sizeof(l), unsafe.Offsetof(l.cb), unsafe.Sizeof(r), unsafe.Offsetof(r.data), unsafe.Offsetof(p.names))
	}
}

func TestSystem(t *testing.T) {
	refreshServices()
	p := procOf(selfPID)
	t.Log(p, len(svcByPID))
	if p.Path == "" || p.Path == "desconocido" {
		t.Fatal(p)
	}
	ls, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	c, err := net.Dial("tcp4", ls.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	port, ok := uint16(ls.Addr().(*net.TCPAddr).Port), false
	for _, r := range tcpTable() {
		ok = ok || r.Port == port && r.Remote.String() == "127.0.0.1" && r.Proc.Path == p.Path
	}
	if !ok {
		t.Fatal("la tabla TCP no contiene la conexión", tcpTable())
	}
	if exe := os.Getenv("AT_EXE"); exe != "" {
		if b := iconRGBA(exe); b == nil || b.W < 16 {
			t.Fatal("sin icono")
		}
		if d := describe(exe); d != "AntiTelemetria" {
			t.Fatal(d)
		}
	}
	b, err := seal([]byte("clave"))
	if err != nil {
		t.Fatal(err)
	}
	if b, err = unseal(b); string(b) != "clave" {
		t.Fatal(b, err)
	}
}

func TestEvents(t *testing.T) {
	e, _ := newEngine(t.TempDir())
	theE, e.demo = e, true
	e.local[netip.MustParseAddr("192.168.1.10")] = true
	// 3008: nombre, tipo, opciones, estado, resultados
	b := []byte{}
	str := func(s string) {
		for _, c := range s + "\x00" {
			b = append(b, byte(c), 0)
		}
	}
	str("log.spotify.com")
	b = append(b, make([]byte, 16)...)
	str("type:  5 x.example.net;::ffff:8.8.4.4;")
	dnsEvent(4, b)
	netEvent(11, []byte{4, 0, 0, 0, 0xe8, 3, 0, 0, 8, 8, 4, 4, 192, 168, 1, 10, 1, 0xbb, 0xc0, 0})
	e.tick(time.Now())
	for _, f := range e.flows {
		if f.Dom != "log.spotify.com" || f.Port != 443 || f.Down != 1000 || f.Cat != "tele" {
			t.Fatalf("%+v", f)
		}
	}
	if len(e.flows) != 1 {
		t.Fatal(len(e.flows))
	}
}

func TestDosPath(t *testing.T) {
	win := os.Getenv("SystemRoot")
	buf := make([]uint16, 512)
	if n, _, _ := k32.NewProc("QueryDosDeviceW").Call(uintptr(unsafe.Pointer(u16(win[:2]))), uintptr(unsafe.Pointer(&buf[0])), 512); n == 0 {
		t.Skip("sin unidades")
	}
	b := append([]byte{7, 1, 0, 0, 9, 9, 9, 9, 9}, make([]byte, 40)...)
	for _, c := range utf16At(&buf[0]) + win[2:] + "\\x.exe\x00otro\x00" {
		b = append(b, byte(c), 0)
	}
	procEvent(b)
	if p := startPath[263]; p != win+"\\x.exe" {
		t.Fatalf("%q", p)
	}
}

// Nada de lo que sale en la lista debe quedarse sin icono: ni los servicios, ni Windows, ni lo que ya no está.
func TestIcons(t *testing.T) {
	win := os.Getenv("SystemRoot")
	for _, id := range []string{win + `\explorer.exe`, win + `\System32\svchost.exe|Dnscache`, win + `\System32\svchost.exe`, "Sistema", "desconocido", `C:\no\existe.exe`} {
		i := appIcon(id)
		if i == nil || i.W < 16 || len(i.Pix) != i.W*i.H*4 {
			t.Error("sin icono:", id)
			continue
		}
		seen := false
		for p := 3; p < len(i.Pix); p += 4 {
			seen = seen || i.Pix[p] > 0
		}
		if !seen {
			t.Error("icono vacío:", id)
		}
	}
	// Todas las aplicaciones de la Store de este PC que tengan ejecutable propio.
	l, _ := filepath.Glob(filepath.Join(os.Getenv("ProgramFiles"), "WindowsApps", "*", "*.exe"))
	n := 0
	for _, p := range l {
		if storeLogo(p) != nil {
			n++
		}
	}
	t.Logf("Store: %d ejecutables, %d con el logotipo del paquete", len(l), n)
}
