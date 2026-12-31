package main

import (
	"bytes"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"unicode/utf16"
	"unsafe"
)

func findProt(id string) (*prot, error) {
	for i := range prots {
		if prots[i].id == id {
			return &prots[i], nil
		}
	}
	return nil, fmt.Errorf("protección desconocida: %s", id)
}

// ---------- Registro ----------

func root(s string) syscall.Handle {
	if s == "HKCU" {
		return syscall.HKEY_CURRENT_USER
	}
	return syscall.HKEY_LOCAL_MACHINE
}

type rawVal struct {
	Exists bool
	Type   uint32
	Data   []byte
}

func regGet(rt, path, name string) (v rawVal, err error) {
	var k syscall.Handle
	e := syscall.RegOpenKeyEx(root(rt), u16(path), 0, syscall.KEY_READ, &k)
	if e == syscall.ERROR_FILE_NOT_FOUND {
		return v, nil
	} else if e != nil {
		return v, e
	}
	defer syscall.RegCloseKey(k)
	var n uint32
	e = syscall.RegQueryValueEx(k, u16(name), nil, &v.Type, nil, &n)
	if e == syscall.ERROR_FILE_NOT_FOUND {
		return v, nil
	} else if e != nil {
		return v, e
	}
	v.Data = make([]byte, n+2)
	if e = syscall.RegQueryValueEx(k, u16(name), nil, &v.Type, &v.Data[0], &n); e != nil {
		return v, e
	}
	v.Data, v.Exists = v.Data[:n], true
	return v, nil
}

func regSet(rt, path, name string, v rawVal) error {
	var k syscall.Handle
	if !v.Exists {
		e := syscall.RegOpenKeyEx(root(rt), u16(path), 0, 2, &k)
		if e == syscall.ERROR_FILE_NOT_FOUND {
			return nil
		} else if e != nil {
			return e
		}
		defer syscall.RegCloseKey(k)
		if r, _, _ := adv.NewProc("RegDeleteValueW").Call(uintptr(k), uintptr(unsafe.Pointer(u16(name)))); r != 0 && syscall.Errno(r) != syscall.ERROR_FILE_NOT_FOUND {
			return syscall.Errno(r)
		}
		return nil
	}
	if r, _, _ := adv.NewProc("RegCreateKeyExW").Call(uintptr(root(rt)), uintptr(unsafe.Pointer(u16(path))), 0, 0, 0, 2, 0, uintptr(unsafe.Pointer(&k)), 0); r != 0 {
		return syscall.Errno(r)
	}
	defer syscall.RegCloseKey(k)
	d := append(v.Data[:len(v.Data):len(v.Data)], 0)
	if r, _, _ := adv.NewProc("RegSetValueExW").Call(uintptr(k), uintptr(unsafe.Pointer(u16(name))), 0, uintptr(v.Type), uintptr(unsafe.Pointer(&d[0])), uintptr(len(v.Data))); r != 0 {
		return syscall.Errno(r)
	}
	return nil
}

func raw(v any) rawVal {
	if n, ok := v.(int); ok {
		return rawVal{true, 4, binary.LittleEndian.AppendUint32(nil, uint32(n))}
	}
	var b []byte
	for _, c := range append(utf16.Encode([]rune(v.(string))), 0) {
		b = binary.LittleEndian.AppendUint16(b, c)
	}
	return rawVal{true, 1, b}
}

// ---------- Copia, aplicar y deshacer ----------

type svcBak struct {
	Start, Delayed uint32
	Running        bool
}
type protBak struct {
	Regs  []rawVal
	Svcs  map[string]svcBak
	Tasks map[string]bool // solo las que existen: estaba activada
}

func dword(v rawVal) uint32 {
	if v.Exists && len(v.Data) >= 4 {
		return binary.LittleEndian.Uint32(v.Data)
	}
	return 0
}

func protectBackup(id string) ([]byte, error) {
	p, err := findProt(id)
	if err != nil {
		return nil, err
	}
	b := protBak{Svcs: map[string]svcBak{}, Tasks: map[string]bool{}}
	for _, r := range p.regs {
		v, err := regGet(r.Root, r.Path, r.Name)
		if err != nil {
			return nil, fmt.Errorf("no se puede leer %s: %w", r.Name, err)
		}
		b.Regs = append(b.Regs, v)
	}
	if len(p.svcs) > 0 {
		refreshServices()
	}
	for _, s := range p.svcs {
		k := `SYSTEM\CurrentControlSet\Services\` + s
		st, err := regGet("HKLM", k, "Start")
		if err != nil {
			return nil, err
		}
		if !st.Exists {
			continue
		}
		dl, _ := regGet("HKLM", k, "DelayedAutostart")
		sb := svcBak{Start: dword(st), Delayed: dword(dl)}
		procMu.Lock()
		for _, l := range svcByPID {
			for _, x := range l {
				sb.Running = sb.Running || strings.EqualFold(x, s)
			}
		}
		procMu.Unlock()
		b.Svcs[s] = sb
	}
	for _, t := range p.tasks {
		out, err := sysCmd("schtasks.exe", `/Query /XML /TN "`+t+`"`)
		if err != nil {
			continue // no existe en esta versión de Windows
		}
		_, set, _ := strings.Cut(strings.ReplaceAll(out, "\x00", ""), "<Settings>")
		b.Tasks[t] = !strings.Contains(set, "<Enabled>false</Enabled>")
	}
	return json.Marshal(b)
}

func protFW(p *prot, on bool) (errs []string) {
	sys := filepath.Join(os.Getenv("SystemRoot"), "System32")
	if p.fwSvc != "" {
		if err := fwApp(ruleName("protección", p.fwSvc), filepath.Join(sys, "svchost.exe"), p.fwSvc, on); err != nil {
			errs = append(errs, err.Error())
		}
	}
	for _, x := range p.exes {
		if err := fwApp(ruleName("protección", x), filepath.Join(sys, x), "", on); err != nil {
			errs = append(errs, err.Error())
		}
	}
	return
}

func protectApply(id string) error {
	p, err := findProt(id)
	if err != nil {
		return err
	}
	errs := protFW(p, true)
	for _, r := range p.regs {
		if err := regSet(r.Root, r.Path, r.Name, raw(r.Val)); err != nil {
			errs = append(errs, r.Name+": "+err.Error())
		}
	}
	for _, s := range p.svcs {
		if v, _ := regGet("HKLM", `SYSTEM\CurrentControlSet\Services\`+s, "Start"); !v.Exists {
			continue
		}
		if _, err := sysCmd("sc.exe", "config "+s+" start= disabled"); err != nil {
			errs = append(errs, err.Error())
		}
		sysCmd("sc.exe", "stop "+s) // falla si ya estaba parado
	}
	for _, t := range p.tasks {
		if _, err := sysCmd("schtasks.exe", `/Query /TN "`+t+`"`); err != nil {
			continue
		}
		if _, err := sysCmd("schtasks.exe", `/Change /Disable /TN "`+t+`"`); err != nil {
			errs = append(errs, err.Error())
		}
	}
	return join(errs)
}

// protectCheck devuelve lo que ya no está como lo dejó protectApply.
func protectCheck(id string) (bad []string) {
	p, err := findProt(id)
	if err != nil {
		return nil
	}
	for _, r := range p.regs {
		v, err := regGet(r.Root, r.Path, r.Name)
		w := raw(r.Val)
		if err == nil && (!v.Exists || v.Type != w.Type || !bytes.Equal(v.Data, w.Data)) {
			bad = append(bad, "Ajuste "+r.Name)
		}
	}
	for _, s := range p.svcs {
		if v, err := regGet("HKLM", `SYSTEM\CurrentControlSet\Services\`+s, "Start"); err == nil && v.Exists && dword(v) != 4 {
			bad = append(bad, "Servicio "+s)
		}
	}
	for _, t := range p.tasks {
		out, err := sysCmd("schtasks.exe", `/Query /XML /TN "`+t+`"`)
		if err != nil {
			continue
		}
		_, set, ok := strings.Cut(strings.ReplaceAll(out, "\x00", ""), "<Settings>")
		if ok && !strings.Contains(set, "<Enabled>false</Enabled>") {
			bad = append(bad, "Tarea "+t[strings.LastIndex(t, `\`)+1:])
		}
	}
	if p.fwSvc != "" && !fwExists(ruleName("protección", p.fwSvc)) {
		bad = append(bad, "Regla del Firewall de "+p.fwSvc)
	}
	for _, x := range p.exes {
		if !fwExists(ruleName("protección", x)) {
			bad = append(bad, "Regla del Firewall de "+x)
		}
	}
	return
}

func protectRevert(id string, bak []byte) error {
	p, err := findProt(id)
	if err != nil {
		return err
	}
	var b protBak
	if err := json.Unmarshal(bak, &b); err != nil || len(b.Regs) != len(p.regs) {
		return fmt.Errorf("la copia de seguridad de «%s» no se puede leer", p.title)
	}
	errs := protFW(p, false)
	for i, r := range p.regs {
		if err := regSet(r.Root, r.Path, r.Name, b.Regs[i]); err != nil {
			errs = append(errs, r.Name+": "+err.Error())
		}
	}
	for s, v := range b.Svcs {
		mode := map[uint32]string{2: "auto", 3: "demand", 4: "disabled"}[v.Start]
		if v.Start == 2 && v.Delayed == 1 {
			mode = "delayed-auto"
		}
		if mode == "" {
			continue
		}
		if _, err := sysCmd("sc.exe", "config "+s+" start= "+mode); err != nil {
			errs = append(errs, err.Error())
			continue
		}
		if v.Delayed == 1 && v.Start != 2 { // sc.exe solo guarda este valor en los de inicio automático
			if err := regSet("HKLM", `SYSTEM\CurrentControlSet\Services\`+s, "DelayedAutostart", raw(1)); err != nil {
				errs = append(errs, err.Error())
			}
		}
		if v.Running {
			sysCmd("sc.exe", "start "+s)
		}
	}
	for t, was := range b.Tasks {
		if was {
			if _, err := sysCmd("schtasks.exe", `/Change /Enable /TN "`+t+`"`); err != nil {
				errs = append(errs, err.Error())
			}
		}
	}
	return join(errs)
}
