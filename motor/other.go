//go:build !windows

package main

import (
	"os"
	"path/filepath"
)

// Sustitutos para probar la interfaz fuera de Windows (siempre con --demo).
func startCapture(*Engine)                 {}
func stopTrace()                           {}
func iconRGBA(string) *rgba                { return nil }
func systemIcon(_, _ string) *rgba         { return nil }
func alreadyRunning() bool                 { return false }
func waitShow()                            { select {} }
func closeOthers()                         {}
func closeOld()                            {}
func renameAutostart(bool) error           { return nil }
func oldDataDir() string                   { return filepath.Join(os.TempDir(), "at-data-antes") }
func hostsPath() string                    { return filepath.Join(os.TempDir(), "hosts-demo") }
func flushDNS()                            {}
func fwApp(_, _, _ string, _ bool) error   { return nil }
func fwIP(_, _ string, _ bool) error       { return nil }
func fwAll(string, bool) error             { return nil }
func seal(b []byte) ([]byte, error)        { return b, nil }
func unseal(b []byte) ([]byte, error)      { return b, nil }
func systemEnglish() bool                  { return os.Getenv("AT_IDIOMA") == "en" }
func isAdmin() bool                        { return true }
func dataDir() string                      { return filepath.Join(os.TempDir(), "at-data") }
func oldBackup() bool                      { return false }
func setAutostart(bool) error              { return nil }
func openURL(string) error                 { return nil }
func protectBackup(string) ([]byte, error) { return []byte("{}"), nil }
func protectApply(string) error            { return nil }
func protectRevert(string, []byte) error   { return nil }

func arpTable() (string, error) { return "", nil }

func fwExists(string) bool { return true }

func protectCheck(string) []string { return nil }
