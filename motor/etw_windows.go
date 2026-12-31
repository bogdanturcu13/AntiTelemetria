package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"net/netip"
	"runtime"
	"strings"
	"syscall"
	"time"
	"unicode/utf16"
	"unsafe"
)

// Captura con ETW, el sistema de eventos del propio Windows: no instala controladores
// ni lee el contenido de las comunicaciones, solo proceso, direcciones y tamaños.

const sessionName = "Chivato"

var (
	guidNet  = syscall.GUID{Data1: 0x7DD42A49, Data2: 0x5329, Data3: 0x4832, Data4: [8]byte{0x8D, 0xFD, 0x43, 0xD9, 0x79, 0x15, 0x3A, 0x88}}
	guidDNS  = syscall.GUID{Data1: 0x1C95126E, Data2: 0x7EEA, Data3: 0x49A9, Data4: [8]byte{0xA3, 0xFE, 0xA3, 0x78, 0xB0, 0x3D, 0xDB, 0x4D}}
	guidProc = syscall.GUID{Data1: 0x22FB2CD6, Data2: 0x0E7B, Data3: 0x422B, Data4: [8]byte{0xA0, 0xC7, 0x2F, 0xAD, 0x1F, 0xD0, 0xE7, 0x16}}
	theE     *Engine
	selfPID  = uint32(syscall.Getpid())
)

type traceProps struct {
	wSize, wProv            uint32
	wCtx, wTime             uint64
	wGuid                   syscall.GUID
	wClient, wFlags         uint32
	bufSize, minBuf, maxBuf uint32
	maxFile, logMode, flush uint32
	enable                  uint32
	age                     int32
	stats                   [6]uint32
	thread                  uintptr
	logOff, nameOff         uint32
	names                   [512]uint16
}

func newProps() *traceProps {
	p := &traceProps{wFlags: 0x20000, wClient: 1, bufSize: 64, minBuf: 8, maxBuf: 64, logMode: 0x100, flush: 1}
	p.wSize = uint32(unsafe.Sizeof(*p))
	p.nameOff = uint32(unsafe.Offsetof(p.names))
	return p
}

type logFile struct {
	file, logger *uint16
	cur          int64
	read, mode   uint32
	_            [88 + 280]byte
	bufCB        uintptr
	sz, fill     uint32
	lost, _      uint32
	cb           uintptr
	kernel, _    uint32
	ctx          uintptr
}

type eventRecord struct {
	size, typ, flags, prop uint16
	tid, pid               uint32
	ts                     int64
	prov                   syscall.GUID
	id                     uint16
	ver, ch, lvl, op       uint8
	task                   uint16
	kw, ptime              uint64
	act                    syscall.GUID
	bctx                   uint32
	extN, dataLen          uint16
	ext, data, uctx        unsafe.Pointer
}

func stopTrace() {
	for _, n := range []string{sessionName, oldName + "App"} {
		adv.NewProc("ControlTraceW").Call(0, uintptr(unsafe.Pointer(u16(n))), uintptr(unsafe.Pointer(newProps())), 1)
	}
}

func startCapture(e *Engine) {
	theE = e
	refreshServices()
	go func() {
		for range time.Tick(10 * time.Second) {
			refreshServices()
		}
	}()
	go func() {
		for {
			e.SetOpen(tcpTable())
			time.Sleep(2 * time.Second)
		}
	}()
	go func() {
		for {
			err := trace()
			e.mu.Lock()
			e.capErr = err.Error()
			e.mu.Unlock()
			time.Sleep(5 * time.Second)
		}
	}()
}

func trace() error {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	stopTrace() // por si quedó abierta de un cierre brusco
	var h uint64
	start := adv.NewProc("StartTraceW")
	if r, _, _ := start.Call(uintptr(unsafe.Pointer(&h)), uintptr(unsafe.Pointer(u16(sessionName))), uintptr(unsafe.Pointer(newProps()))); r != 0 {
		return fmt.Errorf("Windows no deja iniciar la captura (%v)", syscall.Errno(r))
	}
	defer stopTrace()
	for _, g := range []struct {
		id *syscall.GUID
		kw uintptr
	}{{&guidProc, 0x10}, {&guidNet, 0}, {&guidDNS, 0}} {
		if r, _, _ := adv.NewProc("EnableTraceEx2").Call(uintptr(h), uintptr(unsafe.Pointer(g.id)), 1, 4, g.kw, 0, 0, 0); r != 0 {
			return fmt.Errorf("no se pudo activar una fuente de datos (%v)", syscall.Errno(r))
		}
	}
	lf := &logFile{logger: u16(sessionName), mode: 0x100 | 0x10000000, cb: eventCB}
	th, _, err := adv.NewProc("OpenTraceW").Call(uintptr(unsafe.Pointer(lf)))
	if th == ^uintptr(0) {
		return fmt.Errorf("no se pudo abrir la captura (%v)", err)
	}
	theE.mu.Lock()
	theE.capErr = ""
	theE.mu.Unlock()
	t := uint64(th)
	r, _, _ := adv.NewProc("ProcessTrace").Call(uintptr(unsafe.Pointer(&t)), 1, 0, 0)
	adv.NewProc("CloseTrace").Call(th)
	return fmt.Errorf("la captura se ha detenido (código %d); reintentando", r)
}

var eventCB = syscall.NewCallback(func(r *eventRecord) uintptr {
	if r.dataLen == 0 || r.data == nil {
		return 0
	}
	b := unsafe.Slice((*byte)(r.data), int(r.dataLen))
	switch r.prov {
	case guidNet:
		netEvent(r.id, b)
	case guidProc:
		if r.id == 1 {
			procEvent(b)
		}
	case guidDNS:
		if r.id == 3008 && r.pid != selfPID {
			dnsEvent(r.pid, b)
		}
	}
	return 0
})

// procEvent apunta qué programa abre cada proceso. Los datos de red llegan con un segundo
// de retraso: sin esto, los programas que duran menos saldrían como desconocidos.
func procEvent(b []byte) {
	if len(b) < 8 {
		return
	}
	// La posición de la ruta cambia entre versiones de Windows, pero siempre empieza igual.
	i := bytes.Index(b, []byte("\\\x00D\x00e\x00v\x00i\x00c\x00e\x00\\\x00"))
	if i < 0 {
		return
	}
	nt, _ := readStr(b[i:])
	if p := dosPath(nt); p != "" {
		procStarted(binary.LittleEndian.Uint32(b), p)
	}
}

func netEvent(id uint16, b []byte) {
	proto, up, v6 := "TCP", false, false
	switch id {
	case 10:
		up = true
	case 11:
	case 26:
		up, v6 = true, true
	case 27:
		v6 = true
	case 42:
		proto, up = "UDP", true
	case 43:
		proto = "UDP"
	case 58:
		proto, up, v6 = "UDP", true, true
	case 59:
		proto, v6 = "UDP", true
	default:
		return
	}
	n := 4
	if v6 {
		n = 16
	}
	if len(b) < 12+2*n {
		return
	}
	pid, size := binary.LittleEndian.Uint32(b), binary.LittleEndian.Uint32(b[4:])
	if pid == selfPID {
		return
	}
	d, _ := netip.AddrFromSlice(b[8 : 8+n])
	s, _ := netip.AddrFromSlice(b[8+n : 8+2*n])
	dp, sp := binary.BigEndian.Uint16(b[8+2*n:]), binary.BigEndian.Uint16(b[10+2*n:])
	theE.Traffic(procOf(pid), proto, d, dp, s, sp, size, up)
}

func readStr(b []byte) (string, []byte) {
	var u []uint16
	for len(b) >= 2 {
		c := binary.LittleEndian.Uint16(b)
		b = b[2:]
		if c == 0 {
			break
		}
		u = append(u, c)
	}
	return string(utf16.Decode(u)), b
}

func dnsEvent(pid uint32, b []byte) {
	name, b := readStr(b)
	if len(b) < 16 { // tipo, opciones, estado
		return
	}
	res, _ := readStr(b[16:])
	var ips []netip.Addr
	for _, p := range strings.Split(res, ";") {
		if a, err := netip.ParseAddr(strings.TrimSpace(p)); err == nil {
			ips = append(ips, a)
		}
	}
	theE.DNS(procOf(pid), name, ips)
}
