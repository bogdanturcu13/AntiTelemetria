package main

import "net/netip"

type Proc struct{ Name, Path, Svc string }

type TCPRow struct {
	Proc   Proc
	Remote netip.Addr
	Port   uint16
}

type ProtInfo struct {
	ID      string   `json:"id"`
	Title   string   `json:"title"`
	Desc    string   `json:"desc"`
	Note    string   `json:"note,omitempty"`
	Details []string `json:"details"`
	On      bool     `json:"on"`
}
