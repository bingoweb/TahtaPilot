//go:build !linux

package board

import "net"

// peerUID is not available outside Linux. Non-Linux platforms are for
// development only and must run with TP_DEV=1 (AllowAnyForDev).
func peerUID(net.Conn) int { return -1 }
