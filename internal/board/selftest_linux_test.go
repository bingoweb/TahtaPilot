//go:build linux

package board

import (
	"context"
	"os"
	"syscall"
	"testing"
)

func TestSelftestVaultChmodUnderUmask(t *testing.T) {
	r, reports := selftestFixture(t)
	old := syscall.Umask(0o007)
	defer syscall.Umask(old)
	if err := os.RemoveAll(r.vaultDir); err != nil {
		t.Fatal(err)
	}
	if _, err := r.run(context.Background()); err != nil {
		t.Fatal(err)
	}
	vault := (*reports)[0].Checks[6]
	if vault.State != "passed" {
		t.Fatalf("vault check under umask = %+v", vault)
	}
	info, err := os.Stat(r.vaultDir)
	if err != nil {
		t.Fatal(err)
	}
	if info.Mode().Perm() != 0o755 {
		t.Fatalf("vault directory mode = %04o, want 0755", info.Mode().Perm())
	}
}
