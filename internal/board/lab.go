package board

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"math/rand/v2"
	"net/http"
	"os"
	"os/exec"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/reqsign"
	"github.com/taylansoylu/tahtapilot/internal/version"
)

const (
	labFullMaxBytes  = 4 << 20
	labFrameMaxBytes = 200 << 10
	labChunkMaxChars = 48 << 10
	labShellTimeout  = 20 * time.Second
)

var labCommandID = regexp.MustCompile(`^[a-zA-Z0-9_-]{22}$`)
var labErrorCode = regexp.MustCompile(`^[a-z_]{1,32}$`)

type labCommand struct {
	ID   string          `json:"id"`
	Kind string          `json:"kind"`
	Args json.RawMessage `json:"args"`
}

type labAnswer struct {
	ID    string `json:"id"`
	OK    bool   `json:"ok"`
	Error string `json:"error,omitempty"`
	Data  any    `json:"data,omitempty"`
}

type labHandled struct {
	ready  chan struct{}
	answer labAnswer
	kind   string
	postMu sync.Mutex
}

type labShellJob struct {
	kind   string
	done   chan struct{}
	closed bool
	seq    int
	bytes  []byte
	last   bool
	answer labAnswer
}

// labService receives authenticated commands from the existing long-poll.
// Only these fixed kinds can run; no arbitrary file reads or shell commands.
type labService struct {
	ctx         context.Context
	carrier     *LongPoll
	ipc         *IPCServer
	ring        *LogRing
	log         *slog.Logger
	journal     func(context.Context, int) ([]byte, error)
	use         *useTracker
	start       time.Time
	now         func() time.Time
	buildPath   string
	runSelftest func()
	timeout     time.Duration // 20 s in production; short waits in IPC tests

	commitOnce sync.Once
	commit     string
	officeOnce sync.Once
	office     string

	mu           sync.Mutex
	handled      map[string]*labHandled
	order        []string
	active       map[string]*labShellJob
	liveUntil    time.Time
	liveID       string
	liveBusy     bool
	lastFrameAt  time.Time
	shellVersion string
	screen       string
	consoleAt    time.Time
	consoleCount int
}

func (s *labService) clock() time.Time {
	if s.now != nil {
		return s.now()
	}
	return time.Now()
}

func labFail(id, code string) labAnswer {
	return labAnswer{ID: id, OK: false, Error: code}
}

func labOK(id string, data any) labAnswer {
	return labAnswer{ID: id, OK: true, Data: data}
}

func (s *labService) accept(messages []json.RawMessage) {
	for _, raw := range messages {
		var cmd labCommand
		if json.Unmarshal(raw, &cmd) != nil || !labCommandID.MatchString(cmd.ID) {
			continue
		}
		s.submit(cmd)
	}
}

// submit never holds the polling goroutine while waiting for a shell or POST.
// Re-delivered IDs reuse their previous result without running twice.
func (s *labService) submit(cmd labCommand) {
	s.mu.Lock()
	if s.handled == nil {
		s.handled = make(map[string]*labHandled)
	}
	if existing := s.handled[cmd.ID]; existing != nil {
		s.mu.Unlock()
		go func() {
			select {
			case <-s.ctx.Done():
				return
			case <-existing.ready:
				s.sendHandled(existing)
			}
		}()
		return
	}
	task := &labHandled{ready: make(chan struct{}), kind: cmd.Kind}
	s.handled[cmd.ID] = task
	s.mu.Unlock()
	go func() {
		answer := s.execute(cmd)
		s.mu.Lock()
		task.answer = answer
		close(task.ready)
		s.order = append(s.order, cmd.ID)
		for len(s.order) > 64 {
			old := s.order[0]
			s.order = s.order[1:]
			delete(s.handled, old)
		}
		s.mu.Unlock()
		s.sendHandled(task)
	}()
}

// A repeated ID may request a second result, but never a concurrent POST for that ID.
func (s *labService) sendHandled(task *labHandled) {
	task.postMu.Lock()
	defer task.postMu.Unlock()
	s.sendResult(task.answer, task.kind)
}

func (s *labService) sendResult(answer labAnswer, kind string) {
	if s.carrier == nil {
		return
	}
	body, err := json.Marshal(answer)
	if err != nil || len(body) > 64<<10 {
		return
	}
	ctx := s.ctx
	if ctx == nil {
		ctx = context.Background()
	}
	for attempt := 0; attempt < 3 && ctx.Err() == nil; attempt++ {
		if attempt > 0 && !linkSleep(ctx, PollRetryDelay(attempt-1, rand.Float64())) {
			return
		}
		if err = s.carrier.postLab(ctx, "/v1/board/lab/result", body, "application/json"); err == nil {
			return
		}
	}
	if s.log != nil && err != nil {
		s.log.Warn("lab result post failed", "kind", kind, "reason", failureReason(err))
	}
}

func (s *labService) execute(cmd labCommand) labAnswer {
	switch cmd.Kind {
	case "info":
		return labOK(cmd.ID, s.info())
	case "logs":
		var args struct {
			Lines int `json:"lines"`
		}
		_ = json.Unmarshal(cmd.Args, &args)
		if args.Lines < 1 {
			args.Lines = 1
		}
		return labOK(cmd.ID, map[string]any{"lines": s.ring.latest(min(args.Lines, 500))})
	case "journal":
		if s.journal == nil {
			return labFail(cmd.ID, "unsupported")
		}
		var args struct {
			Lines int `json:"lines"`
		}
		_ = json.Unmarshal(cmd.Args, &args)
		ctx := s.ctx
		if ctx == nil {
			ctx = context.Background()
		}
		raw, err := s.journal(ctx, min(max(args.Lines, 1), 500))
		if errors.Is(err, context.DeadlineExceeded) {
			return labFail(cmd.ID, "journal_timeout")
		}
		if err != nil {
			return labFail(cmd.ID, "journal_failed")
		}
		lines := strings.Split(string(raw), "\n")
		if lines[len(lines)-1] == "" {
			lines = lines[:len(lines)-1]
		}
		data := map[string]any{"lines": lines}
		answer := labOK(cmd.ID, data)
		encoded, _ := json.Marshal(answer)
		if len(encoded) > 48<<10 {
			data["truncated"] = true
			for len(lines) > 0 {
				lines = lines[1:]
				data["lines"] = lines
				encoded, _ = json.Marshal(answer)
				if len(encoded) <= 48<<10 {
					break
				}
			}
		}
		return answer
	case "selftest":
		if s.runSelftest != nil {
			s.runSelftest()
		}
		return labOK(cmd.ID, map[string]any{"started": true})
	case "live":
		var args struct {
			Seconds int `json:"seconds"`
		}
		_ = json.Unmarshal(cmd.Args, &args)
		if args.Seconds < 0 {
			args.Seconds = 0
		}
		s.mu.Lock()
		if args.Seconds == 0 {
			s.liveUntil = time.Time{}
			s.liveID = ""
		} else {
			s.liveUntil = s.clock().Add(time.Duration(min(args.Seconds, 600)) * time.Second)
			s.liveID = cmd.ID
			s.lastFrameAt = time.Time{}
		}
		until := s.liveUntil.UnixMilli()
		if args.Seconds == 0 {
			until = 0
		}
		s.mu.Unlock()
		return labOK(cmd.ID, map[string]any{"until": until})
	case "shot", "press", "reload":
		return s.executeShell(cmd, cmd.Kind, "full")
	case "probe":
		return s.executeShell(cmd, "probe", "full")
	default:
		return labFail(cmd.ID, "unknown_kind")
	}
}

func (s *labService) tick() {
	s.mu.Lock()
	if s.liveUntil.IsZero() {
		s.mu.Unlock()
		return
	}
	if !s.clock().Before(s.liveUntil) {
		s.liveUntil = time.Time{}
		s.liveID = ""
		s.mu.Unlock()
		return
	}
	if s.liveBusy || (!s.lastFrameAt.IsZero() && s.clock().Sub(s.lastFrameAt) < 3*time.Second) {
		s.mu.Unlock()
		return
	}
	s.liveBusy = true
	s.lastFrameAt = s.clock()
	id := s.liveID
	s.mu.Unlock()
	go func() {
		_ = s.executeShell(labCommand{ID: id, Kind: "frame"}, "frame", "live")
		s.mu.Lock()
		s.liveBusy = false
		s.mu.Unlock()
	}()
}

func (s *labService) runLive(ctx context.Context) {
	ticker := time.NewTicker(3 * time.Second)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			s.tick()
		}
	}
}

func (s *labService) onHello(f Frame) {
	s.mu.Lock()
	s.shellVersion = f.ShellVersion
	s.screen = f.Screen
	s.mu.Unlock()
}

func (s *labService) onShell(f Frame) {
	if f.T == "lab-console" {
		if f.Level != "warn" && f.Level != "error" {
			return
		}
		s.mu.Lock()
		now := s.clock()
		if now.Sub(s.consoleAt) >= time.Second {
			s.consoleAt, s.consoleCount = now, 0
		}
		if s.consoleCount >= 20 {
			s.mu.Unlock()
			return
		}
		s.consoleCount++
		s.mu.Unlock()
		s.ring.add(logEntry{T: now.UnixMilli(), Src: "shell", Level: f.Level, Msg: f.Msg})
		return
	}
	if f.T != "lab-shot" && f.T != "lab-result" {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	job := s.active[f.ID]
	if job == nil || job.closed {
		return
	}
	finish := func(answer labAnswer) {
		job.answer = answer
		job.closed = true
		close(job.done)
	}
	if f.T == "lab-shot" {
		maxSize := labFullMaxBytes
		if job.kind == "frame" {
			maxSize = labFrameMaxBytes
		}
		if len(f.B64) > labChunkMaxChars || f.Seq != job.seq || job.last {
			finish(labFail(f.ID, "bad_shot"))
			return
		}
		chunk, err := base64.StdEncoding.DecodeString(f.B64)
		if err != nil || len(job.bytes)+len(chunk) > maxSize {
			finish(labFail(f.ID, "bad_shot"))
			return
		}
		job.bytes = append(job.bytes, chunk...)
		job.seq++
		job.last = f.Last
		return
	}
	if !f.OK {
		code := f.Error
		if !labErrorCode.MatchString(code) {
			code = "capture_failed"
		}
		finish(labFail(f.ID, code))
		return
	}
	if (job.kind == "shot" || job.kind == "frame") && (!job.last || len(job.bytes) == 0) {
		finish(labFail(f.ID, "bad_shot"))
		return
	}
	finish(labOK(f.ID, json.RawMessage(f.Data)))
}

func (s *labService) executeShell(cmd labCommand, kind, part string) labAnswer {
	if s.ipc == nil || !s.ipc.ReadyForLab() {
		return labFail(cmd.ID, "shell_offline")
	}
	job := &labShellJob{kind: kind, done: make(chan struct{})}
	s.mu.Lock()
	if s.active == nil {
		s.active = make(map[string]*labShellJob)
	}
	s.active[cmd.ID] = job
	s.mu.Unlock()
	defer func() {
		s.mu.Lock()
		if s.active[cmd.ID] == job {
			delete(s.active, cmd.ID)
		}
		s.mu.Unlock()
	}()
	args := cmd.Args
	if len(args) == 0 {
		args = json.RawMessage("{}")
	}
	if err := s.ipc.Send(Frame{T: "lab", ID: cmd.ID, Kind: kind, Args: args}); err != nil {
		return labFail(cmd.ID, "shell_offline")
	}
	ctx := s.ctx
	if ctx == nil {
		ctx = context.Background()
	}
	limit := s.timeout
	if limit == 0 {
		limit = labShellTimeout
	}
	timer := time.NewTimer(limit)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return labFail(cmd.ID, "shell_timeout")
	case <-timer.C:
		return labFail(cmd.ID, "shell_timeout")
	case <-job.done:
	}
	if !job.answer.OK {
		return job.answer
	}
	if kind == "shot" || kind == "frame" {
		if part == "live" {
			s.mu.Lock()
			active := s.liveID == cmd.ID && s.clock().Before(s.liveUntil)
			s.mu.Unlock()
			if !active {
				return labFail(cmd.ID, "capture_failed")
			}
		}
		if s.carrier == nil {
			return labFail(cmd.ID, "upload_failed")
		}
		path := "/v1/board/lab/shot?id=" + cmd.ID + "&part=" + part
		if err := s.carrier.postLab(ctx, path, job.bytes, "image/jpeg"); err != nil {
			if s.log != nil {
				s.log.Warn("lab shot upload failed", "part", part, "reason", failureReason(err))
			}
			return labFail(cmd.ID, "upload_failed")
		}
	}
	return job.answer
}

func (s *labService) buildCommit() string {
	s.commitOnce.Do(func() {
		path := s.buildPath
		if path == "" {
			path = selftestBuildPath
		}
		stat, err := os.Stat(path)
		if err != nil || stat.Size() > 4<<10 {
			return
		}
		f, err := os.Open(path)
		if err != nil {
			return
		}
		defer f.Close()
		data, err := io.ReadAll(io.LimitReader(f, 4<<10))
		if err != nil {
			return
		}
		var metadata struct {
			Commit string `json:"commit"`
		}
		if json.Unmarshal(data, &metadata) == nil {
			s.commit = metadata.Commit
		}
	})
	return s.commit
}

func (s *labService) officeVersion() string {
	s.officeOnce.Do(func() {
		ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		out, err := exec.CommandContext(ctx, "soffice", "--version").CombinedOutput()
		if err == nil {
			s.office = strings.TrimSpace(strings.SplitN(string(out), "\n", 2)[0])
		}
	})
	return s.office
}

func (s *labService) info() map[string]any {
	now := s.clock()
	data := map[string]any{
		"version": version.Version,
		"commit":  s.buildCommit(),
		"uptimeS": max(0, int64(now.Sub(s.start).Seconds())),
		"os":      "", "endpoint": "", "lastPollMs": int64(0),
		"shellConnected": s.ipc != nil && s.ipc.ReadyForLab(),
		"shellVersion":   "", "screen": "", "office": s.officeVersion(),
		"controlled": s.use != nil && s.use.Get(),
	}
	if s.carrier != nil {
		data["endpoint"], data["lastPollMs"] = s.carrier.labPollStatus()
	}
	s.mu.Lock()
	data["shellVersion"], data["screen"] = s.shellVersion, s.screen
	s.mu.Unlock()
	if osRelease, err := os.ReadFile("/etc/os-release"); err == nil {
		for _, line := range strings.Split(string(osRelease), "\n") {
			if value, ok := strings.CutPrefix(line, "PRETTY_NAME="); ok {
				if name, err := strconv.Unquote(value); err == nil {
					data["os"] = name
				} else {
					data["os"] = value
				}
				break
			}
		}
	}
	if raw, err := os.ReadFile("/proc/meminfo"); err == nil {
		for _, line := range strings.Split(string(raw), "\n") {
			fields := strings.Fields(line)
			if len(fields) < 2 {
				continue
			}
			amount, err := strconv.ParseInt(fields[1], 10, 64)
			if err != nil {
				continue
			}
			switch fields[0] {
			case "MemTotal:":
				data["memTotalMB"] = amount / 1024
			case "MemAvailable:":
				data["memAvailableMB"] = amount / 1024
			}
		}
	}
	if value, ok := diskFreeMB("/"); ok {
		data["diskFreeMB"] = value
	}
	if health := s.health(); health != nil {
		data["health"] = health
	}
	if raw, err := os.ReadFile("/proc/loadavg"); err == nil {
		if fields := strings.Fields(string(raw)); len(fields) > 0 {
			if number, err := strconv.ParseFloat(fields[0], 64); err == nil {
				data["load1"] = number
			}
		}
	}
	return data
}

// postLab uses the same board identity, request canonical form and signed 204
// response verification as the existing Report and Send methods.
func (l *LongPoll) postLab(ctx context.Context, path string, body []byte, mime string) error {
	u, err := l.endpoint(ctx)
	if err != nil {
		return err
	}
	base, _, _ := strings.Cut(path, "?")
	target, err := endpointRequestURL(u, base)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	uri := withNonce(path)
	req, err := http.NewRequestWithContext(ctx, "POST", target+strings.TrimPrefix(uri, base), bytes.NewReader(body))
	if err != nil {
		return l.failed(ctx, u, err)
	}
	when, sig := reqsign.Sign(l.Identity.Private, "POST", uri, l.now(), body)
	req.Header.Set("Content-Type", mime)
	req.Header.Set(reqsign.HeaderBoard, l.BoardID)
	req.Header.Set(reqsign.HeaderTime, when)
	req.Header.Set(reqsign.HeaderSig, sig)
	res, err := l.httpClient().Do(req)
	if err != nil {
		return l.failed(ctx, u, err)
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusUnauthorized && l.receiveClockSkew(res, "POST", uri, when, sig) {
		return ErrClockAdjusted
	}
	if res.StatusCode != http.StatusNoContent {
		return l.failed(ctx, u, &statusError{code: res.StatusCode, text: fmt.Sprintf("lab post HTTP %d", res.StatusCode)})
	}
	if raw, err := io.ReadAll(io.LimitReader(res.Body, 1)); err != nil || len(raw) != 0 {
		return l.failed(ctx, u, fmt.Errorf("lab post %w", errResponseBody))
	}
	if err := l.verifySignature(res, "POST", uri, when, sig, nil); err != nil {
		return l.failed(ctx, u, err)
	}
	l.succeeded()
	return nil
}
