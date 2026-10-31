//go:build !linux

package board

import "os/exec"

func prepareOffice(*exec.Cmd) {}
