package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

const samplePage = "Before latest\n<!-- AUTO:LATEST -->\nOriginal latest.\n<!-- /AUTO:LATEST -->\n" +
	"<!-- AUTO:STATUS -->\nKeep the status unchanged.\n<!-- /AUTO:STATUS -->\n" +
	"<!-- AUTO:HISTORY -->\nOriginal history.\n<!-- /AUTO:HISTORY -->\nAfter history\n"

func renderTestPage(t *testing.T, template, releases, latest, date string) string {
	t.Helper()
	dir := t.TempDir()
	templatePath := filepath.Join(dir, "README.md")
	releasesPath := filepath.Join(dir, "releases.json")
	outputPath := filepath.Join(dir, "rendered.md")
	if err := os.WriteFile(templatePath, []byte(template), 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(releasesPath, []byte(releases), 0600); err != nil {
		t.Fatal(err)
	}
	var output bytes.Buffer
	err := runCommand([]string{"page", "-template", templatePath, "-releases", releasesPath,
		"-latest", latest, "-date", date, "-out", outputPath}, func(string) string { return "" }, &output, time.Now)
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(outputPath)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func TestPageLatest(t *testing.T) {
	got := renderTestPage(t, samplePage, "[]", "0.023", "2026-11-02")
	want := `<p align="center"><b>Son sürüm: 0.023 (Melinda)</b> · 2 Kasım 2026 · <a href="../../releases/download/v0.023/tahtapilot_0.023_amd64.deb">Tahta paketini indir</a></p>`
	if !strings.Contains(got, want) || strings.Contains(got, "Original latest.") {
		t.Fatalf("latest release not rendered as specified: %q", got)
	}
	got = renderTestPage(t, samplePage, "[]", "none", "2026-11-02")
	if got != samplePage {
		t.Fatalf("no latest release should preserve the entire template: %q", got)
	}
}

func TestPageHistoryFromReleases(t *testing.T) {
	type publishedRelease struct {
		TagName     string `json:"tagName"`
		PublishedAt string `json:"publishedAt"`
		Body        string `json:"body"`
	}
	var releases []publishedRelease
	for n := 90; n <= 100; n++ {
		body := fmt.Sprintf("- Change %d\n\nKaynak: abcdef0", n)
		if n == 100 {
			body = "- " + strings.Repeat("ç", 180) + "\n\nKaynak: abcdef0"
		} else if n == 99 {
			body = "- First change\n- Second change\n\nKaynak: abcdef0"
		}
		publishedAt := "2026-10-31T12:34:40Z"
		if n == 100 {
			publishedAt = "2026-10-31T22:30:00Z"
		}
		releases = append(releases, publishedRelease{
			TagName: fmt.Sprintf("v0.%03d", n), PublishedAt: publishedAt, Body: body,
		})
	}
	releases = append(releases, publishedRelease{TagName: "v1.2", PublishedAt: "2026-10-31T12:34:40Z", Body: "- invalid"})
	data, err := json.Marshal(releases)
	if err != nil {
		t.Fatal(err)
	}
	got := renderTestPage(t, samplePage, string(data), "none", "2026-11-01")
	start := strings.Index(got, "<!-- AUTO:HISTORY -->")
	end := strings.Index(got, "<!-- /AUTO:HISTORY -->")
	if start < 0 || end < start {
		t.Fatal("history markers missing")
	}
	history := got[start:end]
	if !strings.Contains(history, "| Sürüm | Tarih | Yenilikler |") {
		t.Fatalf("missing table header: %q", history)
	}
	if strings.Count(history, "| 0.") != 10 || strings.Contains(history, "| 0.090 |") || strings.Contains(history, "| 1.2 |") {
		t.Fatalf("expected only the 10 newest releases: %q", history)
	}
	if !strings.Contains(history, "| 0.099 | 31 Ekim 2026 | First change; Second change |") {
		t.Fatalf("bullet lines must be joined: %q", history)
	}
	if !strings.Contains(history, "| 0.100 | 1 Kasım 2026 | "+strings.Repeat("ç", 159)+"… |") {
		t.Fatalf("long history line must be cut to 160 characters: %q", history)
	}
	if strings.Index(history, "| 0.100 |") >= strings.Index(history, "| 0.099 |") {
		t.Fatalf("newest release must be first: %q", history)
	}
	if strings.Contains(history, "Kaynak:") {
		t.Fatalf("source attribution is not part of the history row: %q", history)
	}
}

func TestPageHistoryIgnoresInstallHeader(t *testing.T) {
	header := "**Tahtaya kuracağın dosya:** `tahtapilot_0.110_amd64.deb`\n\n" +
		"Tahtada yalnızca bu dosyayı indirip çift tıklaman yeterli; uygulama, arka plan hizmeti ve otomatik güncelleme bu tek pakette. Aşağıdaki öteki dosyalar sunucunun ve güncellemenin kendi dosyaları, onları indirmen gerekmiyor.\n\n" +
		"**Bu sürümde:**\n\n"
	releases := []pageRelease{
		{TagName: "v0.110", PublishedAt: "2026-11-01T08:00:00Z", Body: header + "- Yeni not.\n\nKaynak: 1111111"},
		{TagName: "v0.111", PublishedAt: "2026-11-01T08:01:00Z", Body: header + "- Küçük düzeltmeler ve iyileştirmeler.\n\nKaynak: 2222222"},
	}
	data, err := json.Marshal(releases)
	if err != nil {
		t.Fatal(err)
	}
	got := renderTestPage(t, samplePage, string(data), "none", "2026-11-01")
	if strings.Count(got, "| 0.") != 1 || !strings.Contains(got, "| 0.110 | 1 Kasım 2026 | Yeni not. |") ||
		strings.Contains(got, "Tahtaya kuracağın dosya") {
		t.Fatalf("history must hold only the bullet of the release with a real note: %q", got)
	}
}

func TestPageHistoryLinksDetailedNotes(t *testing.T) {
	body := "## Bu sürümde\n\n### Yeni sunucu\n\nGiriş.\n\n- **Uzun.** Anlatım\n\n### İkinci iş\n\n- Bir\n\nKaynak: 1111111"
	data, err := json.Marshal([]pageRelease{{TagName: "v0.370", PublishedAt: "2026-12-18T08:00:00Z", Body: body}})
	if err != nil {
		t.Fatal(err)
	}
	got := renderTestPage(t, samplePage, string(data), "none", "2026-12-18")
	if !strings.Contains(got, "| 0.370 | 18 Aralık 2026 | Yeni sunucu; İkinci iş · [Ayrıntılar](../../releases/tag/v0.370) |") {
		t.Fatalf("history must name the notes and link to them: %q", got)
	}
}

func TestPageHistoryEmptyKeepsTemplate(t *testing.T) {
	got := renderTestPage(t, samplePage, "[]", "none", "2026-11-01")
	if got != samplePage {
		t.Fatalf("empty releases must retain the template: %q", got)
	}
}

func TestPageHistorySkipsReleasesWithoutNotes(t *testing.T) {
	releases := []pageRelease{
		{TagName: "v0.101", PublishedAt: "2026-11-01T08:00:00Z", Body: "- First real change\n\nKaynak: 1111111"},
		{TagName: "v0.102", PublishedAt: "2026-11-01T08:01:00Z", Body: "- Küçük düzeltmeler ve iyileştirmeler.\n\nKaynak: 2222222"},
		{TagName: "v0.103", PublishedAt: "2026-11-01T08:02:00Z", Body: "- Küçük düzeltmeler ve iyileştirmeler.\n\nKaynak: 3333333"},
		{TagName: "v0.104", PublishedAt: "2026-11-01T08:03:00Z", Body: "- Second real change\n\nKaynak: 4444444"},
		{TagName: "v0.105", PublishedAt: "2026-11-01T08:04:00Z", Body: "Kaynak: 5555555"},
		{TagName: "v0.106", PublishedAt: "2026-11-01T08:05:00Z", Body: "- Küçük düzeltmeler ve iyileştirmeler.\n\nKaynak: 6666666"},
	}
	data, err := json.Marshal(releases)
	if err != nil {
		t.Fatal(err)
	}
	got := renderTestPage(t, samplePage, string(data), "none", "2026-11-01")
	if strings.Count(got, "| 0.") != 2 ||
		!strings.Contains(got, "| 0.104 | 1 Kasım 2026 | Second real change |") ||
		!strings.Contains(got, "| 0.101 | 1 Kasım 2026 | First real change |") ||
		strings.Index(got, "| 0.104 |") >= strings.Index(got, "| 0.101 |") ||
		strings.Contains(got, "Küçük düzeltmeler ve iyileştirmeler.") {
		t.Fatalf("history must contain only the two releases with real notes: %q", got)
	}
	data, err = json.Marshal([]pageRelease{releases[1], releases[2], releases[5]})
	if err != nil {
		t.Fatal(err)
	}
	got = renderTestPage(t, samplePage, string(data), "none", "2026-11-01")
	if got != samplePage {
		t.Fatalf("fallback-only history must keep the template unchanged: %q", got)
	}
}

func TestPageKeepsTemplateOutsideMarkers(t *testing.T) {
	template := "Preserved header\r\n" + samplePage +
		"<!-- AUTO:SCREENSHOTS -->\n<img src=\"assets/demo.png\">\n<!-- /AUTO:SCREENSHOTS -->\nPreserved footer\r\n"
	got := renderTestPage(t, template, `[{"tagName":"v0.001","publishedAt":"2026-11-01T09:00:00Z","body":"- First"}]`,
		"0.001", "2026-11-01")
	if !strings.HasPrefix(got, "Preserved header\r\nBefore latest\n") ||
		!strings.HasSuffix(got, "<!-- /AUTO:SCREENSHOTS -->\nPreserved footer\r\n") ||
		!strings.Contains(got, "<!-- AUTO:STATUS -->\nKeep the status unchanged.\n<!-- /AUTO:STATUS -->") ||
		!strings.Contains(got, "<!-- AUTO:SCREENSHOTS -->\n<img src=\"assets/demo.png\">\n<!-- /AUTO:SCREENSHOTS -->") {
		t.Fatalf("template outside generated markers changed: %q", got)
	}
}
