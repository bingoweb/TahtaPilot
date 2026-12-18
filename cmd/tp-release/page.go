package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"regexp"
	"sort"
	"strings"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/update"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

var pageReleaseTagPattern = regexp.MustCompile(`^v[0-9]+\.[0-9]{3}$`)

var pageMonthNames = [...]string{
	"Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
	"Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık",
}

type pageRelease struct {
	TagName     string `json:"tagName"`
	PublishedAt string `json:"publishedAt"`
	Body        string `json:"body"`
}

func writeReleasePage(templatePath, releasesPath, latest, date, outputPath string) error {
	template, err := os.ReadFile(templatePath)
	if err != nil {
		return err
	}
	releases, err := os.ReadFile(releasesPath)
	if err != nil {
		return err
	}
	page, err := renderReleasePage(string(template), string(releases), latest, date)
	if err != nil {
		return err
	}
	return os.WriteFile(outputPath, []byte(page), 0644)
}

func renderReleasePage(template, releases, latest, date string) (string, error) {
	if latest != "none" {
		if !releaseVersionPattern.MatchString(latest) {
			return "", errors.New("invalid latest release version")
		}
		turkishDate, err := pageDate(date)
		if err != nil {
			return "", err
		}
		latestHTML := fmt.Sprintf(
			`<p align="center"><b>Son sürüm: %s (%s)</b> · %s · <a href="../../releases/download/v%s/tahtapilot_%s_amd64.deb">Tahta paketini indir</a></p>`,
			latest, version.Codename(latest), turkishDate, latest, latest,
		)
		template, err = replacePageMarker(template, "LATEST", latestHTML)
		if err != nil {
			return "", err
		}
	}
	history, err := pageHistory(releases)
	if err != nil {
		return "", err
	}
	if history != "" {
		return replacePageMarker(template, "HISTORY", history)
	}
	return template, nil
}

func pageDate(date string) (string, error) {
	d, err := time.Parse("2006-01-02", date)
	if err != nil {
		return "", fmt.Errorf("invalid release date: %w", err)
	}
	return fmt.Sprintf("%d %s %d", d.Day(), pageMonthNames[int(d.Month())-1], d.Year()), nil
}

func replacePageMarker(template, section, contents string) (string, error) {
	open := "<!-- AUTO:" + section + " -->"
	close := "<!-- /AUTO:" + section + " -->"
	start := strings.Index(template, open)
	if start < 0 {
		return "", fmt.Errorf("missing %s marker", section)
	}
	start += len(open)
	end := strings.Index(template[start:], close)
	if end < 0 {
		return "", fmt.Errorf("missing closing %s marker", section)
	}
	end += start
	return template[:start] + "\n" + contents + "\n" + template[end:], nil
}

func linesAfter(body, prefix string) []string {
	var out []string
	for line := range strings.SplitSeq(body, "\n") {
		if after, ok := strings.CutPrefix(strings.TrimSuffix(line, "\r"), prefix); ok {
			out = append(out, after)
		}
	}
	return out
}

func pageHistory(releasesJSON string) (string, error) {
	var published []pageRelease
	if err := json.Unmarshal([]byte(releasesJSON), &published); err != nil {
		return "", fmt.Errorf("invalid releases JSON: %w", err)
	}
	var releases []pageRelease
	for _, release := range published {
		if !pageReleaseTagPattern.MatchString(release.TagName) {
			continue
		}
		bullets := linesAfter(release.Body, "- ")
		if len(bullets) == 0 || (len(bullets) == 1 && bullets[0] == "Küçük düzeltmeler ve iyileştirmeler.") {
			continue
		}
		releases = append(releases, release)
	}
	if len(releases) == 0 {
		return "", nil
	}
	sort.SliceStable(releases, func(i, j int) bool {
		return update.CompareVersion(strings.TrimPrefix(releases[i].TagName, "v"), strings.TrimPrefix(releases[j].TagName, "v")) > 0
	})
	if len(releases) > 10 {
		releases = releases[:10]
	}
	var table strings.Builder
	table.WriteString("| Sürüm | Tarih | Yenilikler |\n| --- | --- | --- |")
	for _, release := range releases {
		publishedAt, err := time.Parse(time.RFC3339, release.PublishedAt)
		if err != nil {
			return "", fmt.Errorf("invalid release publication timestamp: %w", err)
		}
		date, err := pageDate(publishedAt.In(time.FixedZone("TRT", 3*60*60)).Format("2006-01-02"))
		if err != nil {
			return "", err
		}
		// The titles of the notes and the way to all of them; releases before
		// 2026-12-18 have only bullets.
		var notes string
		if titles := linesAfter(release.Body, "### "); len(titles) > 0 {
			notes = fmt.Sprintf("%s · [Ayrıntılar](../../releases/tag/%s)", strings.Join(titles, "; "), release.TagName)
		} else {
			notes = strings.Join(linesAfter(release.Body, "- "), "; ")
			if runes := []rune(notes); len(runes) > 160 {
				notes = string(runes[:159]) + "…"
			}
		}
		fmt.Fprintf(&table, "\n| %s | %s | %s |", strings.TrimPrefix(release.TagName, "v"), date, notes)
	}
	return table.String(), nil
}
