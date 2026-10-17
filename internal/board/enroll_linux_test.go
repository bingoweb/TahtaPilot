package board

import (
	"context"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"testing"
)

func TestEnrollmentReceiptSafetyOnLinux(t *testing.T) {
	t.Parallel()
	for _, symlink := range []bool{false, true} {
		t.Run(map[bool]string{false: "permissions", true: "symlink"}[symlink], func(t *testing.T) {
			cfg := enrollmentConfig(t)
			ts := enrollmentServer(t, func(w http.ResponseWriter, r *http.Request) {
				value := enrollmentPayload(t, r, cfg)
				replyEnrollment(w, enrollmentResponse(value.PublicKey))
			})
			if _, err := Enroll(context.Background(), cfg, NewEndpointSelector([]*url.URL{mustURL(t, ts.URL)}, nil)); err != nil {
				t.Fatal(err)
			}
			for _, name := range []string{"identity.json", "server_key.json"} {
				info, err := os.Stat(filepath.Join(cfg.StateDir, name))
				if err != nil || info.Mode().Perm() != 0600 {
					t.Fatalf("%s does not have mode 0600", name)
				}
			}
			path := filepath.Join(cfg.StateDir, "server_key.json")
			if symlink {
				target := filepath.Join(cfg.StateDir, "receipt.json")
				if err := os.Rename(path, target); err != nil {
					t.Fatal(err)
				}
				if err := os.Symlink(target, path); err != nil {
					t.Fatal(err)
				}
			} else {
				if err := os.Chmod(path, 0644); err != nil {
					t.Fatal(err)
				}
			}
			if _, err := Enroll(context.Background(), cfg, nil); err == nil {
				t.Fatal("unsafe receipt was trusted")
			}
		})
	}
}
