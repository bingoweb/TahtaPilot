// Scenario runner and Turkish Markdown report for the remote board laboratory.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"time"
	"unicode"
)

type scenarioFile struct {
	Name  string         `json:"name"`
	Steps []scenarioStep `json:"steps"`
}

type scenarioStep struct {
	Do         string          `json:"do"`
	Name       string          `json:"name"`
	Target     string          `json:"target"`
	Type       string          `json:"type"`
	File       string          `json:"file"`
	Path       string          `json:"path"`
	Args       json.RawMessage `json:"args"`
	Equals     json.RawMessage `json:"equals"`
	Ms         int             `json:"ms"`
	TimeoutMs  int             `json:"timeoutMs"`
	Lines      int             `json:"lines"`
	Times      int             `json:"times"`
	MinPass    int             `json:"minPass"`
	Steps      []scenarioStep  `json:"steps"`
	MaxMs      int             `json:"maxMs"`
	Unique     bool            `json:"unique"`
	PadToBytes int             `json:"padToBytes"`
	Generate   string          `json:"generate"`
}

type runState struct{ sent string }

type repeatResult struct {
	Name                      string
	Passed, Attempts, MinPass int
	P50, P95                  time.Duration
}

type stepResult struct {
	Index    int
	Action   string
	OK       bool
	Error    string
	Duration time.Duration
}

type reportData struct {
	Name    string
	Board   string
	Version string
	Started time.Time
	Steps   []stepResult
	Shots   []string
	Logs    []string
	Repeats []repeatResult
}

func safeFilename(name string) bool {
	if name == "" || len([]rune(name)) > 80 {
		return false
	}
	for _, ch := range name {
		if !unicode.IsLetter(ch) && !unicode.IsDigit(ch) && ch != '-' && ch != '_' {
			return false
		}
	}
	return true
}

func markdownCell(text string) string {
	return strings.ReplaceAll(strings.ReplaceAll(strings.ReplaceAll(text, "|", "\\|"), "\n", " "), "\r", " ")
}

func renderReport(r reportData) string {
	var b strings.Builder
	fmt.Fprintf(&b, "# Laboratuvar: %s\n\n", markdownCell(r.Name))
	short := r.Board
	if len(short) > 8 {
		short = short[:8]
	}
	fmt.Fprintf(&b, "- Tahta: %s\n- Sürüm: %s\n- Başlangıç (TRT): %s\n\n",
		short, markdownCell(r.Version), localTime(r.Started).Format("02.01.2006 15:04:05"))
	if len(r.Repeats) > 0 {
		b.WriteString("| Deneme | Başarı | minPass | p50 | p95 | Sonuç |\n|---|---|---|---|---|---|\n")
		for _, repeat := range r.Repeats {
			result := "geçti"
			if repeat.Passed < repeat.MinPass {
				result = "kaldı"
			}
			fmt.Fprintf(&b, "| %s | %d/%d | %d | %s | %s | %s |\n", markdownCell(repeat.Name), repeat.Passed, repeat.Attempts, repeat.MinPass, repeat.P50.Round(time.Millisecond), repeat.P95.Round(time.Millisecond), result)
		}
		b.WriteByte('\n')
	}
	b.WriteString("| # | Adım | Sonuç | Süre |\n|---|---|---|---|\n")
	for _, step := range r.Steps {
		result := "geçti"
		if !step.OK {
			result = "kaldı"
			if step.Error != "" {
				result += ": " + step.Error
			}
		}
		fmt.Fprintf(&b, "| %d | %s | %s | %s |\n", step.Index,
			markdownCell(step.Action), markdownCell(result), step.Duration.Round(time.Millisecond))
	}
	if len(r.Shots) > 0 {
		b.WriteString("\n## Görüntüler\n\n")
		for _, image := range r.Shots {
			fmt.Fprintf(&b, "- %s\n", image)
		}
	}
	if len(r.Logs) > 0 {
		b.WriteString("\n## Son 50 günlük satırı\n\n")
		for _, line := range r.Logs {
			fmt.Fprintf(&b, "- %s\n", strings.ReplaceAll(line, "\n", " "))
		}
	}
	return b.String()
}

func deepAt(root map[string]any, dotted string) (any, bool) {
	if dotted == "" {
		return nil, false
	}
	var value any = root
	for _, key := range strings.Split(dotted, ".") {
		if key == "" {
			return nil, false
		}
		parent, ok := value.(map[string]any)
		if !ok {
			return nil, false
		}
		value, ok = parent[key]
		if !ok {
			return nil, false
		}
	}
	return value, true
}

func waitContext(ctx context.Context, delay time.Duration) error {
	if delay <= 0 {
		return nil
	}
	timer := time.NewTimer(delay)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-timer.C:
		return nil
	}
}

func (c *labClient) awaitState(ctx context.Context, board, path string, expected any, max time.Duration) error {
	if max <= 0 {
		return errors.New("invalid timeoutMs")
	}
	deadline := time.Now().Add(max)
	for {
		state, _, err := c.getState(ctx, board)
		if err == nil {
			value, ok := deepAt(state, path)
			if ok && reflect.DeepEqual(value, expected) {
				return nil
			}
		} else if err.Error() != "no_state" {
			return err
		}
		remaining := time.Until(deadline)
		if remaining <= 0 {
			return errors.New("timeout")
		}
		sleep := 500 * time.Millisecond
		if remaining < sleep {
			sleep = remaining
		}
		if err := waitContext(ctx, sleep); err != nil {
			return err
		}
	}
}

func (c *labClient) checkState(ctx context.Context, board, path string, expected any) error {
	state, _, err := c.getState(ctx, board)
	if err != nil {
		return err
	}
	value, ok := deepAt(state, path)
	if !ok || !reflect.DeepEqual(value, expected) {
		return errors.New("expect_failed")
	}
	return nil
}

func (c *labClient) logs(ctx context.Context, board string, lines int) ([]string, error) {
	result, _, err := c.command(ctx, board, "logs", map[string]any{"lines": lines})
	if err != nil {
		return nil, err
	}
	var content struct {
		Lines []json.RawMessage `json:"lines"`
	}
	if json.Unmarshal(result.Data, &content) != nil {
		return nil, errors.New("invalid logs response")
	}
	var output []string
	for _, raw := range content.Lines {
		output = append(output, strings.TrimSpace(string(raw)))
	}
	return output, nil
}

func (c *labClient) scenarioStep(ctx context.Context, board boardItem, step scenarioStep, index int, directory string, state *runState) (string, string, error) {
	switch step.Do {
	case "info", "selftest":
		result, _, err := c.command(ctx, board.Board, step.Do, map[string]any{})
		if err != nil {
			return "", "", err
		}
		if step.Do == "info" {
			var data struct {
				Version string `json:"version"`
			}
			_ = json.Unmarshal(result.Data, &data)
			return "", data.Version, nil
		}
		return "", "", nil
	case "shot":
		if !safeFilename(step.Name) {
			return "", "", errors.New("invalid shot name")
		}
		file := fmt.Sprintf("%02d-%s.jpg", index, step.Name)
		_, _, _, err := c.shot(ctx, board.Board, filepath.Join(directory, file))
		return file, "", err
	case "press":
		if step.Target == "" {
			return "", "", errors.New("missing target")
		}
		_, _, err := c.command(ctx, board.Board, "press", map[string]any{"target": step.Target})
		return "", "", err
	case "intent":
		if step.Type == "" {
			return "", "", errors.New("missing intent type")
		}
		args := map[string]any{}
		if len(step.Args) != 0 && (json.Unmarshal(step.Args, &args) != nil || args == nil) {
			return "", "", errors.New("invalid intent args")
		}
		_, _, err := c.command(ctx, board.Board, "intent", map[string]any{"type": step.Type, "args": args})
		return "", "", err
	case "send":
		state.sent = ""
		path, cleanup, err := prepareSend(c.root, step)
		if err != nil {
			return "", "", err
		}
		defer cleanup()
		state.sent, _, err = c.upload(ctx, board.Board, path)
		return "", "", err
	case "wait":
		if step.Ms < 0 || step.Ms > 60000 {
			return "", "", errors.New("invalid wait")
		}
		return "", "", waitContext(ctx, time.Duration(step.Ms)*time.Millisecond)
	case "until", "expect":
		var equals any
		if len(step.Equals) == 0 || json.Unmarshal(step.Equals, &equals) != nil || step.Path == "" {
			return "", "", errors.New("invalid state expectation")
		}
		if step.Do == "expect" {
			return "", "", c.checkState(ctx, board.Board, step.Path, equals)
		}
		if value, ok := equals.(string); ok && value == "$sent" {
			if state.sent == "" {
				return "", "", errors.New("no sent material")
			}
			equals = state.sent
		}
		if step.MaxMs < 0 {
			return "", "", errors.New("invalid maxMs")
		}
		timeout := step.TimeoutMs
		if timeout == 0 {
			timeout = 30000
		}
		begin := time.Now()
		err := c.awaitState(ctx, board.Board, step.Path, equals, time.Duration(timeout)*time.Millisecond)
		if err == nil && step.MaxMs > 0 && time.Since(begin) > time.Duration(step.MaxMs)*time.Millisecond {
			err = errors.New("maxMs exceeded")
		}
		return "", "", err
	case "logs":
		lines := step.Lines
		if lines == 0 {
			lines = 200
		}
		if lines < 1 || lines > 500 {
			return "", "", errors.New("invalid lines")
		}
		_, err := c.logs(ctx, board.Board, lines)
		return "", "", err
	default:
		return "", "", errors.New("unknown scenario step")
	}
}

func (c *labClient) runRepeat(ctx context.Context, board boardItem, step scenarioStep, index int, directory string, state *runState, report *reportData) error {
	if step.Name == "" || step.MinPass < 1 || step.Times < step.MinPass || step.Times > 50 || len(step.Steps) == 0 {
		return errors.New("invalid repeat")
	}
	for _, inner := range step.Steps {
		if inner.Do == "repeat" {
			return errors.New("nested repeat")
		}
	}
	summary := repeatResult{Name: step.Name, Attempts: step.Times, MinPass: step.MinPass}
	var durations []time.Duration
	for attempt := 1; attempt <= step.Times; attempt++ {
		passed := true
		prefix := fmt.Sprintf("%02d-%02d", index, attempt)
		for i, inner := range step.Steps {
			begin := time.Now()
			image, version, err := c.scenarioStep(ctx, board, inner, i+1, filepath.Join(directory, prefix), state)
			if inner.Do == "until" {
				durations = append(durations, time.Since(begin))
			}
			if version != "" {
				report.Version = version
			}
			if err != nil {
				passed = false
				break
			}
			if image != "" {
				report.Shots = append(report.Shots, filepath.ToSlash(filepath.Join(prefix, image)))
			}
		}
		if passed {
			summary.Passed++
		}
	}
	if len(durations) > 0 {
		slices.Sort(durations)
		n := len(durations)
		summary.P50, summary.P95 = durations[(50*n+99)/100-1], durations[(95*n+99)/100-1]
	}
	report.Repeats = append(report.Repeats, summary)
	if summary.Passed < summary.MinPass {
		return errors.New("repeat minPass not reached")
	}
	return nil
}

func (c *labClient) runScenario(ctx context.Context, board boardItem, file, directory string, out io.Writer) error {
	path := file
	if !filepath.IsAbs(file) {
		path = filepath.Join(c.root, file)
	}
	raw, err := os.ReadFile(path)
	if err != nil {
		return errors.New("scenario file not found")
	}
	if len(raw) > 1<<20 {
		return errors.New("scenario file too large")
	}
	var scenario scenarioFile
	if json.Unmarshal(raw, &scenario) != nil || !safeFilename(scenario.Name) || len(scenario.Steps) == 0 {
		return errors.New("invalid scenario")
	}
	started := c.now()
	if directory == "" {
		directory = filepath.Join(c.root, "var", "lab",
			localTime(started).Format("20060102-150405")+"-"+scenario.Name)
	}
	if err := os.MkdirAll(directory, 0700); err != nil {
		return errors.New("report directory failed")
	}
	report := reportData{Name: scenario.Name, Board: board.Board, Version: board.Version, Started: started}
	if report.Version == "" {
		report.Version = "bilinmiyor"
	}
	// Scenarios without an info step still need the board version for the report.
	hasInfo := false
	for _, step := range scenario.Steps {
		if step.Do == "info" {
			hasInfo = true
			break
		}
	}
	if !hasInfo {
		if result, _, infoErr := c.command(ctx, board.Board, "info", map[string]any{}); infoErr == nil {
			var data struct {
				Version string `json:"version"`
			}
			if json.Unmarshal(result.Data, &data) == nil && data.Version != "" {
				report.Version = data.Version
			}
		}
	}
	var failed error
	var state runState
	for i, step := range scenario.Steps {
		begin := time.Now()
		var image, version string
		var stepErr error
		if step.Do == "repeat" {
			stepErr = c.runRepeat(ctx, board, step, i+1, directory, &state, &report)
		} else {
			image, version, stepErr = c.scenarioStep(ctx, board, step, i+1, directory, &state)
		}
		if version != "" {
			report.Version = version
		}
		if stepErr == nil && image != "" {
			report.Shots = append(report.Shots, image)
		}
		result := stepResult{Index: i + 1, Action: step.Do, OK: stepErr == nil, Duration: time.Since(begin)}
		if stepErr != nil {
			result.Error = stepErr.Error()
		}
		report.Steps = append(report.Steps, result)
		if stepErr == nil {
			printLine(out, fmt.Sprintf("%02d %s geçti", i+1, step.Do))
			continue
		}
		printLine(out, fmt.Sprintf("%02d %s kaldı: %s", i+1, step.Do, stepErr))
		failed = stepErr
		// Only fetch records for the report. Never retry the failed scenario step.
		logCtx, cancel := context.WithTimeout(context.Background(), 35*time.Second)
		if logLines, logsErr := c.logs(logCtx, board.Board, 50); logsErr == nil {
			if len(logLines) > 50 {
				logLines = logLines[len(logLines)-50:]
			}
			report.Logs = logLines
		}
		cancel()
		if step.Do == "repeat" {
			continue
		}
		break
	}
	if err := os.WriteFile(filepath.Join(directory, "report.md"), []byte(renderReport(report)), 0600); err != nil {
		return errors.New("report write failed")
	}
	printLine(out, filepath.Join(directory, "report.md"))
	return failed
}

func (c *labClient) live(ctx context.Context, board string, seconds int, directory string, out io.Writer) error {
	if seconds < 0 || seconds > 600 {
		return errors.New("invalid seconds")
	}
	_, _, err := c.command(ctx, board, "live", map[string]any{"seconds": seconds})
	if err != nil {
		return err
	}
	if seconds == 0 {
		printLine(out, "ok")
		return nil
	}
	defer func() {
		stopCtx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
		defer cancel()
		// Stopping is a new command, not a retry of a failed scenario step.
		_, _ = c.beginCommand(stopCtx, board, "live", map[string]any{"seconds": 0})
	}()
	if directory == "" {
		directory = filepath.Join(c.root, "shots",
			board[:8]+"-"+localTime(c.now()).Format("20060102-150405")+"-live")
	}
	deadline := time.Now().Add(time.Duration(seconds) * time.Second)
	last := ""
	saved := 0
	for {
		if time.Now().After(deadline) {
			return nil
		}
		code, data, header, err := c.request(ctx, http.MethodGet,
			"/v1/lab/boards/"+board+"/live", nil, maxLiveJPEG)
		if err != nil {
			return err
		}
		if code == http.StatusOK {
			at := header.Get("X-TP-Shot-At")
			if at != "" && at != last {
				if len(data) < 3 || !bytes.Equal(data[:3], []byte{0xff, 0xd8, 0xff}) {
					return errors.New("invalid jpeg")
				}
				saved++
				name := fmt.Sprintf("%03d.jpg", saved)
				file := filepath.Join(directory, name)
				if err := writeJPEG(file, data); err != nil {
					return errors.New("frame save failed")
				}
				last = at
				printLine(out, file)
			}
		} else if code != http.StatusNotFound {
			return errorCode(code, data)
		}
		remaining := time.Until(deadline)
		if remaining <= 0 {
			return nil
		}
		sleep := 3 * time.Second
		if remaining < sleep {
			sleep = remaining
		}
		if err := waitContext(ctx, sleep); err != nil {
			return err
		}
	}
}
