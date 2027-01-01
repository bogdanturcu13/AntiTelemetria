package main

import (
	"encoding/binary"
	"fmt"
	"net/netip"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"syscall"
	"time"
	"unsafe"
)

var (
	k32     = syscall.NewLazyDLL("kernel32.dll")
	adv     = syscall.NewLazyDLL("advapi32.dll")
	iphlp   = syscall.NewLazyDLL("iphlpapi.dll")
	verdll  = syscall.NewLazyDLL("version.dll")
	sh32    = syscall.NewLazyDLL("shell32.dll")
	u32     = syscall.NewLazyDLL("user32.dll")
	gdi     = syscall.NewLazyDLL("gdi32.dll")
	crypt32 = syscall.NewLazyDLL("crypt32.dll")
	dnsapi  = syscall.NewLazyDLL("dnsapi.dll")

	pQueryImage = k32.NewProc("QueryFullProcessImageNameW")
)

func u16(s string) *uint16 { p, _ := syscall.UTF16PtrFromString(s); return p }

// ---------- Procesos ----------

type procEntry struct {
	p  Proc
	at time.Time
}

var (
	procMu    sync.Mutex
	procCache = map[uint32]procEntry{}
	svcByPID  = map[uint32][]string{}
	descCache = map[string]string{}
	startPath = map[uint32]string{} // programa con el que arrancó cada proceso
	drives    = map[string]string{} // \Device\HarddiskVolume3 -> C:
)

func procStarted(pid uint32, path string) {
	procMu.Lock()
	defer procMu.Unlock()
	delete(procCache, pid) // Windows reutiliza los números de proceso
	if len(startPath) > 5000 {
		startPath = map[uint32]string{}
	}
	startPath[pid] = path
}

// dosPath pasa \Device\HarddiskVolume3\x.exe a C:\x.exe.
func dosPath(nt string) string {
	for try := 0; try < 2; try++ {
		for dev, l := range drives {
			if len(nt) > len(dev) && nt[len(dev)] == '\\' && strings.EqualFold(nt[:len(dev)], dev) {
				return l + nt[len(dev):]
			}
		}
		if try == 0 {
			m := map[string]string{}
			buf := make([]uint16, 512)
			for c := 'A'; c <= 'Z'; c++ {
				l := string(c) + ":"
				if n, _, _ := k32.NewProc("QueryDosDeviceW").Call(uintptr(unsafe.Pointer(u16(l))), uintptr(unsafe.Pointer(&buf[0])), uintptr(len(buf))); n != 0 {
					m[syscall.UTF16ToString(buf)] = l
				}
			}
			drives = m
		}
	}
	return ""
}

func procOf(pid uint32) Proc {
	procMu.Lock()
	defer procMu.Unlock()
	c, ok := procCache[pid]
	if ok && time.Since(c.at) < 20*time.Second {
		return c.p
	}
	p := Proc{Name: "Proceso desconocido", Path: "desconocido"}
	switch {
	case pid == 4 || pid == 0:
		p = Proc{Name: "Sistema de Windows", Path: "Sistema"}
	default:
		h, err := syscall.OpenProcess(0x1000, false, pid)
		if err != nil {
			if ok && c.p.Path != "desconocido" { // ya ha terminado: se mantiene lo último que se supo
				p = c.p
			} else if s := startPath[pid]; s != "" {
				p = Proc{Name: describe(s), Path: s}
			}
			break
		}
		buf := make([]uint16, 1024)
		n := uint32(len(buf))
		r, _, _ := pQueryImage.Call(uintptr(h), 0, uintptr(unsafe.Pointer(&buf[0])), uintptr(unsafe.Pointer(&n)))
		syscall.CloseHandle(h)
		if r != 0 {
			p.Path = syscall.UTF16ToString(buf[:n])
			p.Name = describe(p.Path)
			if s := svcByPID[pid]; len(s) > 0 && strings.EqualFold(filepath.Base(p.Path), "svchost.exe") {
				p.Svc = strings.Join(s, ",")
				p.Name = "Servicio " + strings.Join(s, ", ")
			}
		}
	}
	if len(procCache) > 5000 {
		procCache = map[uint32]procEntry{}
	}
	procCache[pid] = procEntry{p, time.Now()}
	return p
}

// describe lee la descripción del ejecutable (p. ej. "Google Chrome").
func describe(path string) string {
	if d, ok := descCache[path]; ok {
		return d
	}
	name := strings.TrimSuffix(filepath.Base(path), filepath.Ext(path))
	defer func() { descCache[path] = name }()
	sz, _, _ := verdll.NewProc("GetFileVersionInfoSizeW").Call(uintptr(unsafe.Pointer(u16(path))), 0)
	if sz == 0 {
		return name
	}
	b := make([]byte, sz)
	if r, _, _ := verdll.NewProc("GetFileVersionInfoW").Call(uintptr(unsafe.Pointer(u16(path))), 0, sz, uintptr(unsafe.Pointer(&b[0]))); r == 0 {
		return name
	}
	q := verdll.NewProc("VerQueryValueW")
	var tr *[2]uint16
	var n uint32
	if r, _, _ := q.Call(uintptr(unsafe.Pointer(&b[0])), uintptr(unsafe.Pointer(u16(`\VarFileInfo\Translation`))), uintptr(unsafe.Pointer(&tr)), uintptr(unsafe.Pointer(&n))); r == 0 || n < 4 {
		return name
	}
	var s *uint16
	sub := fmt.Sprintf(`\StringFileInfo\%04x%04x\FileDescription`, tr[0], tr[1])
	if r, _, _ := q.Call(uintptr(unsafe.Pointer(&b[0])), uintptr(unsafe.Pointer(u16(sub))), uintptr(unsafe.Pointer(&s)), uintptr(unsafe.Pointer(&n))); r != 0 && n > 1 {
		if d := strings.TrimSpace(syscall.UTF16ToString(unsafe.Slice(s, n))); d != "" && len(d) < 80 {
			name = d
		}
	}
	return name
}

type svcRow struct {
	name, disp *uint16
	st         [9]uint32
}

func refreshServices() {
	scm, _, _ := adv.NewProc("OpenSCManagerW").Call(0, 0, 4)
	if scm == 0 {
		return
	}
	defer adv.NewProc("CloseServiceHandle").Call(scm)
	buf := make([]byte, 256*1024)
	var need, n, resume uint32
	m := map[uint32][]string{}
	for {
		r, _, err := adv.NewProc("EnumServicesStatusExW").Call(scm, 0, 0x30, 1, uintptr(unsafe.Pointer(&buf[0])), uintptr(len(buf)),
			uintptr(unsafe.Pointer(&need)), uintptr(unsafe.Pointer(&n)), uintptr(unsafe.Pointer(&resume)), 0)
		if r == 0 && err != syscall.Errno(234) {
			return
		}
		for _, s := range unsafe.Slice((*svcRow)(unsafe.Pointer(&buf[0])), n) {
			m[s.st[7]] = append(m[s.st[7]], utf16At(s.name))
		}
		if r != 0 || n == 0 {
			break
		}
	}
	procMu.Lock()
	svcByPID = m
	procMu.Unlock()
}

func utf16At(p *uint16) string {
	if p == nil {
		return ""
	}
	n := 0
	for *(*uint16)(unsafe.Add(unsafe.Pointer(p), n*2)) != 0 {
		n++
	}
	return syscall.UTF16ToString(unsafe.Slice(p, n))
}

// ---------- Conexiones TCP abiertas ----------

func tcpTable() (rows []TCPRow) {
	for _, af := range []uintptr{2, 23} {
		size := uint32(64 * 1024)
		var b []byte
		var r uintptr = 122
		for i := 0; i < 5 && r == 122; i++ {
			b = make([]byte, size+4096)
			size = uint32(len(b))
			r, _, _ = iphlp.NewProc("GetExtendedTcpTable").Call(uintptr(unsafe.Pointer(&b[0])), uintptr(unsafe.Pointer(&size)), 0, af, 5, 0)
		}
		if r != 0 {
			continue
		}
		le := binary.LittleEndian
		n, w := int(le.Uint32(b)), 24
		if af == 23 {
			w = 56
		}
		for i := 0; i < n && 4+(i+1)*w <= len(b); i++ {
			x := b[4+i*w:]
			var ip netip.Addr
			var port uint16
			var st, pid uint32
			if af == 2 {
				st, pid = le.Uint32(x), le.Uint32(x[20:])
				ip, _ = netip.AddrFromSlice(x[12:16])
				port = binary.BigEndian.Uint16(x[16:])
			} else {
				st, pid = le.Uint32(x[48:]), le.Uint32(x[52:])
				ip, _ = netip.AddrFromSlice(x[24:40])
				port = binary.BigEndian.Uint16(x[44:])
			}
			if st == 5 && pid != 0 {
				rows = append(rows, TCPRow{procOf(pid), ip, port})
			}
		}
	}
	return
}

// ---------- Iconos ----------

func iconRGBA(path string) *rgba { return iconAt(path, 0) }

func iconAt(path string, n int) *rgba {
	var hic uintptr
	sh32.NewProc("ExtractIconExW").Call(uintptr(unsafe.Pointer(u16(path))), uintptr(n), uintptr(unsafe.Pointer(&hic)), 0, 1)
	return iconPix(hic)
}

// systemIcon es el icono con el que Windows muestra lo que no tiene logotipo propio.
func systemIcon(path, svc string) *rgba {
	if svc != "" { // el engranaje de la ventana de Servicios
		if i := iconAt(filepath.Join(os.Getenv("SystemRoot"), "System32", "filemgmt.dll"), 0); i != nil {
			return i
		}
	}
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	co := syscall.NewLazyDLL("ole32.dll")
	if r, _, _ := co.NewProc("CoInitializeEx").Call(0, 2); r == 0 || r == 1 {
		defer co.NewProc("CoUninitialize").Call()
	}
	if path == "Sistema" {
		var s struct {
			size       uint32
			icon       uintptr
			sys, index int32
			path       [260]uint16
		}
		s.size = uint32(unsafe.Sizeof(s))
		sh32.NewProc("SHGetStockIconInfo").Call(94, 0x100, uintptr(unsafe.Pointer(&s))) // el PC
		if i := iconPix(s.icon); i != nil {
			return i
		}
	}
	var f struct {
		icon  uintptr
		index int32
		attr  uint32
		name  [260]uint16
		kind  [80]uint16
	}
	sh32.NewProc("SHGetFileInfoW").Call(uintptr(unsafe.Pointer(u16("programa.exe"))), 0x80, uintptr(unsafe.Pointer(&f)), unsafe.Sizeof(f), 0x100|0x10)
	return iconPix(f.icon)
}

// iconPix copia los puntos de un icono y lo libera.
func iconPix(hic uintptr) *rgba {
	if hic == 0 {
		return nil
	}
	defer u32.NewProc("DestroyIcon").Call(hic)
	var ii struct {
		icon, x, y  uint32
		mask, color uintptr
	}
	if r, _, _ := u32.NewProc("GetIconInfo").Call(hic, uintptr(unsafe.Pointer(&ii))); r == 0 {
		return nil
	}
	del := gdi.NewProc("DeleteObject")
	defer del.Call(ii.mask)
	if ii.color == 0 {
		return nil
	}
	defer del.Call(ii.color)
	var bm struct {
		t, w, h, wb int32
		pl, bpp     uint16
		bits        uintptr
	}
	gdi.NewProc("GetObjectW").Call(ii.color, unsafe.Sizeof(bm), uintptr(unsafe.Pointer(&bm)))
	if bm.w <= 0 || bm.h <= 0 || bm.w > 256 || bm.h > 256 {
		return nil
	}
	hdr := struct {
		size        uint32
		w, h        int32
		planes, bpp uint16
		comp, img   uint32
		xp, yp      int32
		used, imp   uint32
		_           [4]uint32
	}{size: 40, w: bm.w, h: -bm.h, planes: 1, bpp: 32}
	px := make([]byte, int(bm.w*bm.h*4))
	dc, _, _ := u32.NewProc("GetDC").Call(0)
	defer u32.NewProc("ReleaseDC").Call(0, dc)
	if r, _, _ := gdi.NewProc("GetDIBits").Call(dc, ii.color, 0, uintptr(bm.h), uintptr(unsafe.Pointer(&px[0])), uintptr(unsafe.Pointer(&hdr)), 0); r == 0 {
		return nil
	}
	alpha := false
	for i := 0; i < len(px); i += 4 {
		px[i], px[i+2] = px[i+2], px[i]
		alpha = alpha || px[i+3] != 0
	}
	if !alpha {
		for i := 3; i < len(px); i += 4 {
			px[i] = 255
		}
	}
	return &rgba{int(bm.w), int(bm.h), px}
}

// ---------- Utilidades del sistema ----------

// systemEnglish: fuera de España y Latinoamérica la app se ve en inglés. En un Windows en catalán,
// euskera o gallego se usa el español.
func systemEnglish() bool {
	r, _, _ := syscall.NewLazyDLL("kernel32.dll").NewProc("GetUserDefaultUILanguage").Call()
	switch r & 0x3ff {
	case 0x0a, 0x03, 0x2d, 0x56:
		return false
	}
	return true
}

// sysCmd ejecuta una herramienta de System32 sin abrir ventana. args va literal.
func sysCmd(exe, args string) (string, error) {
	p := filepath.Join(os.Getenv("SystemRoot"), "System32", exe)
	c := exec.Command(p)
	c.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: 0x08000000, CmdLine: `"` + p + `" ` + args}
	b, err := c.CombinedOutput()
	if err != nil {
		msg := strings.Join(strings.Fields(strings.ToValidUTF8(string(b), "?")), " ")
		if len(msg) > 200 {
			msg = msg[:200]
		}
		return string(b), fmt.Errorf("%s: %s (%v)", exe, msg, err)
	}
	return string(b), nil
}

func hostsPath() string {
	return filepath.Join(os.Getenv("SystemRoot"), "System32", "drivers", "etc", "hosts")
}
func flushDNS() { dnsapi.NewProc("DnsFlushResolverCache").Call() }

func fwExists(name string) bool {
	_, err := sysCmd("netsh.exe", `advfirewall firewall show rule name="`+name+`"`)
	return err == nil
}

func fwRule(name, cond string, on bool, dirs ...string) error {
	if strings.ContainsAny(name+strings.ReplaceAll(cond, `"`, ""), "\"\r\n") {
		return errT("nombre no válido para una regla")
	}
	if fwExists(name) {
		if _, err := sysCmd("netsh.exe", `advfirewall firewall delete rule name="`+name+`"`); err != nil {
			return err
		}
	}
	if !on {
		return nil
	}
	for _, d := range dirs {
		if _, err := sysCmd("netsh.exe", `advfirewall firewall add rule name="`+name+`" dir=`+d+` action=block enable=yes profile=any `+cond); err != nil {
			return err
		}
	}
	return nil
}

func fwApp(name, path, svc string, on bool) error {
	c := `program="` + path + `"`
	if svc != "" {
		c += ` service="` + svc + `"`
	}
	return fwRule(name, c, on, "out", "in")
}
func fwIP(name, ip string, on bool) error { return fwRule(name, "remoteip="+ip, on, "out", "in") }
func fwAll(name string, on bool) error    { return fwRule(name, "", on, "out", "in") }

type blob struct {
	n uint32
	p *byte
}

func dpapi(fn string, in []byte) ([]byte, error) {
	if len(in) == 0 {
		return nil, nil
	}
	i, o := blob{uint32(len(in)), &in[0]}, blob{}
	r, _, err := crypt32.NewProc(fn).Call(uintptr(unsafe.Pointer(&i)), 0, 0, 0, 0, 1, uintptr(unsafe.Pointer(&o)))
	if r == 0 {
		return nil, err
	}
	b := append([]byte(nil), unsafe.Slice(o.p, o.n)...)
	k32.NewProc("LocalFree").Call(uintptr(unsafe.Pointer(o.p)))
	return b, nil
}
func seal(b []byte) ([]byte, error)   { return dpapi("CryptProtectData", b) }
func unseal(b []byte) ([]byte, error) { return dpapi("CryptUnprotectData", b) }

func isAdmin() bool {
	r, _, _ := sh32.NewProc("IsUserAnAdmin").Call()
	return r != 0
}

func dataDir() string    { return filepath.Join(os.Getenv("ProgramData"), "Chivato", "app") }
func oldDataDir() string { return filepath.Join(os.Getenv("ProgramData"), oldName, "app") }
func oldBackup() bool {
	_, err := os.Stat(filepath.Join(os.Getenv("ProgramData"), oldName, "backup.json"))
	return err == nil
}

var showEvt uintptr

// alreadyRunning avisa a la copia que ya está abierta para que muestre su ventana.
func alreadyRunning() bool {
	h, _, err := k32.NewProc("CreateEventW").Call(0, 0, 0, uintptr(unsafe.Pointer(u16("ChivatoMostrar"))))
	showEvt = h
	if h != 0 && err == syscall.ERROR_ALREADY_EXISTS {
		k32.NewProc("SetEvent").Call(h)
		return true
	}
	return false
}

// quitMsg pide a otra copia que se cierre bien. Contesta quitOK; las anteriores a la 1.3 no lo conocen.
const quitMsg, quitOK = 0x8000 + 9, 0x4154

// closeOthers cierra las demás copias abiertas, con ventana o en segundo plano, y espera a que terminen.
func closeOthers() {
	closeNamed(appName)
	closeNamed(oldName)
}

// closeOld cierra AntiTelemetria: las dos a la vez se pisarían los bloqueos.
func closeOld() { closeNamed(oldName) }

func closeNamed(name string) {
	find := u32.NewProc("FindWindowExW")
	class := uintptr(unsafe.Pointer(u16(name + "Bandeja")))
	title := uintptr(unsafe.Pointer(u16(name)))
	for i := 0; i < 8; i++ {
		h, _, _ := find.Call(0, 0, class, 0)
		if h == 0 {
			return
		}
		var pid uint32
		u32.NewProc("GetWindowThreadProcessId").Call(h, uintptr(unsafe.Pointer(&pid)))
		p, err := syscall.OpenProcess(syscall.SYNCHRONIZE|syscall.PROCESS_TERMINATE, false, pid)
		if err != nil {
			return
		}
		var ans uintptr
		u32.NewProc("SendMessageTimeoutW").Call(h, quitMsg, 0, 0, 2, 3000, uintptr(unsafe.Pointer(&ans)))
		wait := uint32(20000) // restablece internet y guarda antes de salir
		if ans != quitOK {
			wait = 6000
			for w := uintptr(0); ; {
				if w, _, _ = find.Call(0, w, 0, title); w == 0 {
					break
				}
				var q uint32
				u32.NewProc("GetWindowThreadProcessId").Call(w, uintptr(unsafe.Pointer(&q)))
				if q == pid {
					u32.NewProc("PostMessageW").Call(w, 0x10, 0, 0) // WM_CLOSE
				}
			}
		}
		if r, _ := syscall.WaitForSingleObject(p, wait); r != 0 {
			syscall.TerminateProcess(p, 0)
			syscall.WaitForSingleObject(p, 5000)
		}
		syscall.CloseHandle(p)
	}
}

func waitShow() {
	if showEvt == 0 {
		select {}
	}
	syscall.WaitForSingleObject(syscall.Handle(showEvt), syscall.INFINITE)
}

// setAutostart copia el programa a Archivos de programa (donde solo escribe un
// administrador) y crea una tarea de inicio de sesión con esa copia.
func setAutostart(on bool) error {
	const tn = appName + " inicio"
	if !on {
		return delTask(tn)
	}
	self, err := os.Executable()
	if err != nil {
		return err
	}
	dst := filepath.Join(os.Getenv("ProgramFiles"), "Chivato", "Chivato.exe")
	if !strings.EqualFold(self, dst) {
		b, err := os.ReadFile(self)
		if err != nil {
			return err
		}
		if err = os.MkdirAll(filepath.Dir(dst), 0755); err != nil {
			return err
		}
		if err = os.WriteFile(dst, b, 0755); err != nil {
			return err
		}
	}
	_, err = sysCmd("schtasks.exe", `/Create /F /SC ONLOGON /RL HIGHEST /TN "`+tn+`" /TR "\"`+dst+`\" --fondo"`)
	return err
}

func delTask(tn string) error {
	_, err := sysCmd("schtasks.exe", `/Delete /F /TN "`+tn+`"`)
	return err
}

// renameAutostart cambia la tarea de inicio con el nombre anterior por la nueva.
func renameAutostart(on bool) error {
	old := oldName + " inicio"
	if _, err := sysCmd("schtasks.exe", `/Query /TN "`+old+`"`); err != nil {
		return nil
	}
	if on {
		if err := setAutostart(true); err != nil {
			return err
		}
	}
	if err := delTask(old); err != nil {
		return err
	}
	// La copia que abría esa tarea. Si está instalada, la quita el instalador.
	dir := filepath.Join(os.Getenv("ProgramFiles"), oldName)
	if _, err := os.Stat(filepath.Join(dir, "unins000.exe")); err != nil {
		os.Remove(filepath.Join(dir, oldName+".exe"))
		os.Remove(dir) // solo si queda vacía
	}
	return nil
}

// openURL abre una página a través del Explorador, para que el navegador no herede los permisos de administrador.
func openURL(u string) error {
	return exec.Command(filepath.Join(os.Getenv("SystemRoot"), "explorer.exe"), u).Start()
}

func arpTable() (string, error) { return sysCmd("arp.exe", "-a") }
