package board

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"time"
)

var sofficeCmd = "soffice"
var sofficeTimeout = 120 * time.Second

var officeMutex sync.Mutex
var pdfPagePattern = regexp.MustCompile(`/Type\s*/Page\b`)

// convertToPDF serializes all LibreOffice conversions with a fixed profile.
// The subprocess receives exactly the three production environment variables.
func convertToPDF(ctx context.Context, source, dir string) (int, error) {
	officeMutex.Lock()
	defer officeMutex.Unlock()

	limitCtx, cancel := context.WithTimeout(ctx, sofficeTimeout)
	defer cancel()
	cmd := exec.CommandContext(limitCtx, sofficeCmd,
		"-env:UserInstallation=file:///var/lib/tahtapilot/lo-profile",
		"--headless", "--norestore", "--nolockcheck",
		"--convert-to", "pdf", "--outdir", dir, source)
	cmd.Env = []string{"HOME=/var/lib/tahtapilot", "PATH=/usr/bin:/bin", "LANG=tr_TR.UTF-8"}
	prepareOffice(cmd)
	cmd.WaitDelay = 5 * time.Second
	if err := cmd.Run(); err != nil {
		if errors.Is(limitCtx.Err(), context.DeadlineExceeded) {
			return 0, fmt.Errorf("office conversion timed out")
		}
		return 0, fmt.Errorf("office conversion failed")
	}
	base := filepath.Base(source)
	target := filepath.Join(dir, strings.TrimSuffix(base, filepath.Ext(base))+".pdf")
	pdf, err := os.ReadFile(target)
	if err != nil || !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		return 0, fmt.Errorf("office conversion produced no valid PDF")
	}
	pages := len(pdfPagePattern.FindAll(pdf, -1))
	if pages == 0 {
		return 0, fmt.Errorf("office conversion produced an empty PDF")
	}
	return pages, nil
}
