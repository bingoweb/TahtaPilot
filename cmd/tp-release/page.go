package main

import (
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

var pageSectionPattern = regexp.MustCompile(`^## ([0-9]+\.[0-9]{3}) — ([0-9]{4}-[0-9]{2}-[0-9]{2})$`)

var pageMonthNames = [...]string{
	"Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
	"Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık",
}

type pageRelease struct {
	version string
	date    string
	bullets []string
}

func writeReleasePage(templatePath, changelogPath, latest, date, outputPath string) error {
	template, err := os.ReadFile(templatePath)
	if err != nil {
		return err
	}
	changelog, err := os.ReadFile(changelogPath)
	if err != nil {
		return err
	}
	page, err := renderReleasePage(string(template), string(changelog), latest, date)
	if err != nil {
		return err
	}
	return os.WriteFile(outputPath, []byte(page), 0644)
}

func renderReleasePage(template, changelog, latest, date string) (string, error) {
	if latest != "none" {
		if !releaseVersionPattern.MatchString(latest) {
			return "", errors.New("invalid latest release version")
		}
		turkishDate, err := pageDate(date)
		if err != nil {
			return "", err
		}
		latestHTML := fmt.Sprintf(
			`<p align="center"><b>Son sürüm: %s (%s)</b> · %s · <a href="../../releases/latest">İndir</a></p>`,
			latest, version.Codename(latest), turkishDate,
		)
		template, err = replacePageMarker(template, "LATEST", latestHTML)
		if err != nil {
			return "", err
		}
	}
	history, err := pageHistory(changelog)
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

func pageHistory(changelog string) (string, error) {
	var releases []pageRelease
	for _, line := range strings.Split(changelog, "\n") {
		line = strings.TrimSuffix(line, "\r")
		if match := pageSectionPattern.FindStringSubmatch(line); match != nil {
			releases = append(releases, pageRelease{version: match[1], date: match[2]})
			continue
		}
		if len(releases) != 0 && strings.HasPrefix(line, "- ") {
			last := &releases[len(releases)-1]
			last.bullets = append(last.bullets, strings.TrimPrefix(line, "- "))
		}
	}
	if len(releases) == 0 {
		return "", nil
	}
	sort.SliceStable(releases, func(i, j int) bool {
		return update.CompareVersion(releases[i].version, releases[j].version) > 0
	})
	if len(releases) > 10 {
		releases = releases[:10]
	}
	var table strings.Builder
	table.WriteString("| Sürüm | Tarih | Yenilikler |\n| --- | --- | --- |")
	for _, release := range releases {
		date, err := pageDate(release.date)
		if err != nil {
			return "", err
		}
		notes := strings.Join(release.bullets, "; ")
		if runes := []rune(notes); len(runes) > 160 {
			notes = string(runes[:159]) + "…"
		}
		fmt.Fprintf(&table, "\n| %s | %s | %s |", release.version, date, notes)
	}
	return table.String(), nil
}
