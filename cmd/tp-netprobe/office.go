package main

import (
	"context"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

var sofficeCmd = "soffice"
var gstCmd = "gst-launch-1.0"

type officeMeasurement struct {
	File  string `json:"file"`
	State string `json:"state"`
	MS    int64  `json:"ms"`
	Pages int    `json:"pages"`
}

type mediaMeasurement struct {
	File  string `json:"file"`
	State string `json:"state"`
}

type localContentResult struct {
	LibreOffice *string             `json:"libreoffice"`
	Office      []officeMeasurement `json:"office"`
	Media       []mediaMeasurement  `json:"media"`
}

var pageTypePattern = regexp.MustCompile(`/Type\s*/Page\b`)

func runLocalContentChecks(ctx context.Context, dir string) localContentResult {
	result := localContentResult{Office: []officeMeasurement{}, Media: []mediaMeasurement{}}
	sofficePath, sofficeError := exec.LookPath(sofficeCmd)
	if sofficeError == nil {
		versionCtx, cancel := context.WithTimeout(ctx, 3*time.Second)
		output, err := exec.CommandContext(versionCtx, sofficePath, "--version").Output()
		cancel()
		if err == nil {
			version := strings.SplitN(strings.TrimSpace(string(output)), "\n", 2)[0]
			result.LibreOffice = &version
		}
	}
	for _, filename := range []string{"ornek.docx", "ornek.pptx"} {
		check := officeMeasurement{File: filename, State: "unavailable"}
		if sofficeError == nil {
			check.State = "failed"
			started := time.Now()
			workDir, err := os.MkdirTemp("", "tp-office-")
			if err == nil {
				convertCtx, cancel := context.WithTimeout(ctx, 120*time.Second)
				profile := "file://" + filepath.ToSlash(filepath.Join(workDir, "lo"))
				cmd := exec.CommandContext(convertCtx, sofficePath,
					"-env:UserInstallation="+profile, "--headless", "--norestore", "--nolockcheck",
					"--convert-to", "pdf", "--outdir", workDir, filepath.Join(dir, filename))
				cmd.Stdout, cmd.Stderr = io.Discard, io.Discard
				runError := cmd.Run()
				cancel()
				if runError == nil {
					pdf := filepath.Join(workDir, strings.TrimSuffix(filename, filepath.Ext(filename))+".pdf")
					data, readError := os.ReadFile(pdf)
					if readError == nil && strings.HasPrefix(string(data), "%PDF-") {
						check.State, check.Pages = "ok", len(pageTypePattern.FindAll(data, -1))
					}
				}
				_ = os.RemoveAll(workDir)
			}
			check.MS = time.Since(started).Milliseconds()
		}
		result.Office = append(result.Office, check)
	}
	gstPath, gstErr := exec.LookPath(gstCmd)
	for _, filename := range []string{"ornek-h264.mp4", "ornek-vp9.webm", "ornek.mp3"} {
		check := mediaMeasurement{File: filename, State: "unavailable"}
		if gstErr == nil {
			check.State = "failed"
			decodeCtx, cancel := context.WithTimeout(ctx, 60*time.Second)
			cmd := exec.CommandContext(decodeCtx, gstPath, "-q", "filesrc", "location="+filepath.Join(dir, filename), "!", "decodebin", "!", "fakesink", "sync=false")
			cmd.Stdout, cmd.Stderr = io.Discard, io.Discard
			if cmd.Run() == nil {
				check.State = "ok"
			}
			cancel()
		}
		result.Media = append(result.Media, check)
	}
	return result
}
