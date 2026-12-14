package board

import (
	"bufio"
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

const labTestID = "abcdefghijklmnopqrstuv"

func TestLabInfoFields(t *testing.T) {
	for _, tc := range []struct {
		name, payload, want string
		missing             bool
	}{
		{name: "release metadata", payload: `{"version":"0.176","commit":"abc123"}`, want: "abc123"},
		{name: "missing build metadata", missing: true},
		{name: "large metadata", payload: strings.Repeat("x", 5<<10)},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "build.json")
			if !tc.missing {
				if err := os.WriteFile(path, []byte(tc.payload), 0o600); err != nil {
					t.Fatal(err)
				}
			}
			s := &labService{buildPath: path, start: time.Now().Add(-time.Minute)}
			result := s.execute(labCommand{ID: labTestID, Kind: "info"})
			if !result.OK {
				t.Fatalf("info failed: %+v", result)
			}
			data, ok := result.Data.(map[string]any)
			if !ok || data["commit"] != tc.want || data["version"] == nil || data["uptimeS"] == nil {
				t.Fatalf("info fields: %+v", result)
			}
			_, hasHealth := data["health"]
			if hasHealth != (runtime.GOOS == "linux") {
				t.Fatalf("unexpected health presence on %s: %+v", runtime.GOOS, data)
			}
			// P-32 requires one read per daemon, including failed attempts.
			if err := os.WriteFile(path, []byte(`{"commit":"later"}`), 0o600); err != nil {
				t.Fatal(err)
			}
			if again := s.execute(labCommand{ID: labTestID, Kind: "info"}); again.Data.(map[string]any)["commit"] != tc.want {
				t.Fatalf("build metadata was read again: %+v", again)
			}
		})
	}
}

func TestLabLogsReturnsNewest(t *testing.T) {
	ring := newLogRing()
	for i := int64(1); i <= 5; i++ {
		ring.add(logEntry{T: i, Src: "daemon", Level: "info", Msg: string(rune('0' + i))})
	}
	s := &labService{ring: ring}
	result := s.execute(labCommand{ID: labTestID, Kind: "logs", Args: json.RawMessage(`{"lines":2}`)})
	if !result.OK {
		t.Fatalf("logs failed: %+v", result)
	}
	lines := result.Data.(map[string]any)["lines"].([]logEntry)
	if len(lines) != 2 || lines[0].Msg != "4" || lines[1].Msg != "5" {
		t.Fatalf("logs not newest first window in chronological order: %+v", lines)
	}
}

func TestLabUnknownKind(t *testing.T) {
	result := (&labService{}).execute(labCommand{ID: labTestID, Kind: "command"})
	if result.OK || result.Error != "unknown_kind" {
		t.Fatalf("unknown command accepted: %+v", result)
	}
}

func TestLabJournalUnsupported(t *testing.T) {
	result := (&labService{}).execute(labCommand{ID: labTestID, Kind: "journal", Args: json.RawMessage("{\"lines\":200}")})
	if result.OK || result.Error != "unsupported" {
		t.Fatalf("journal without runner: %+v", result)
	}
}

func TestLabJournalTimeout(t *testing.T) {
	s := &labService{ctx: t.Context(), journal: func(context.Context, int) ([]byte, error) {
		return nil, context.DeadlineExceeded
	}}
	result := s.execute(labCommand{ID: labTestID, Kind: "journal", Args: json.RawMessage("{\"lines\":200}")})
	if result.OK || result.Error != "journal_timeout" {
		t.Fatalf("journal timeout: %+v", result)
	}
}

func TestLabJournalTruncatesOldestLines(t *testing.T) {
	lines := make([]string, 2000)
	for i := range lines {
		lines[i] = fmt.Sprintf("%04d %s", i, strings.Repeat("x", 100))
	}
	s := &labService{ctx: t.Context(), journal: func(_ context.Context, n int) ([]byte, error) {
		if n != 500 {
			t.Errorf("journal lines = %d, want 500", n)
		}
		return []byte(strings.Join(lines, "\n") + "\n"), nil
	}}
	result := s.execute(labCommand{ID: labTestID, Kind: "journal", Args: json.RawMessage("{\"lines\":500}")})
	if !result.OK {
		t.Fatalf("journal failed: %+v", result)
	}
	raw, err := json.Marshal(result)
	if err != nil || len(raw) > 48<<10 {
		t.Fatalf("journal result size = %d, err = %v", len(raw), err)
	}
	var decoded struct {
		Data struct {
			Lines     []string
			Truncated bool
		}
	}
	if err := json.Unmarshal(raw, &decoded); err != nil {
		t.Fatal(err)
	}
	got := decoded.Data.Lines
	if !decoded.Data.Truncated || len(got) == 0 || len(got) >= len(lines) {
		t.Fatalf("journal truncation = %t, lines = %d", decoded.Data.Truncated, len(got))
	}
	for i, line := range got {
		if line != lines[len(lines)-len(got)+i] {
			t.Fatalf("journal did not keep the newest lines")
		}
	}
}

func TestLabFailedResultLogsKindOnce(t *testing.T) {
	ring := newLogRing()
	var posts atomic.Int32
	carrier := labTestCarrier(t, func(r *http.Request) (int, []byte, bool) {
		if r.URL.Path == "/v1/board/lab/result" {
			posts.Add(1)
		}
		return http.StatusServiceUnavailable, nil, true
	})
	s := &labService{ctx: t.Context(), carrier: carrier, log: slog.New(newLogRingHandler(slog.NewTextHandler(io.Discard, nil), ring))}
	s.submit(labCommand{ID: labTestID, Kind: "selftest"})
	deadline := time.Now().Add(8 * time.Second)
	for time.Now().Before(deadline) && len(ring.latest(10)) == 0 {
		time.Sleep(10 * time.Millisecond)
	}
	logs := ring.latest(10)
	if posts.Load() != 3 || len(logs) != 1 || logs[0].Level != "warn" ||
		logs[0].Msg != "lab result post failed kind=selftest reason=http_503" {
		t.Fatalf("failed result posts = %d, logs = %+v", posts.Load(), logs)
	}
}

func TestLabSelftestStarts(t *testing.T) {
	var calls atomic.Int32
	s := &labService{runSelftest: func() { calls.Add(1) }}
	result := s.execute(labCommand{ID: labTestID, Kind: "selftest"})
	if !result.OK || calls.Load() != 1 || result.Data.(map[string]any)["started"] != true {
		t.Fatalf("selftest start: result=%+v, calls=%d", result, calls.Load())
	}
}

func TestLabLiveStopsAtZeroAndAtUntil(t *testing.T) {
	now := time.Unix(1_800_000_000, 0)
	s := &labService{now: func() time.Time { return now }, ctx: context.Background()}
	result := s.execute(labCommand{ID: labTestID, Kind: "live", Args: json.RawMessage(`{"seconds":700}`)})
	if !result.OK || result.Data.(map[string]any)["until"] != now.Add(600*time.Second).UnixMilli() {
		t.Fatalf("live cap is not ten minutes: %+v", result)
	}
	now = now.Add(601 * time.Second)
	s.tick()
	if !s.liveUntil.IsZero() {
		t.Fatalf("live did not stop at until: %v", s.liveUntil)
	}
	result = s.execute(labCommand{ID: labTestID, Kind: "live", Args: json.RawMessage(`{"seconds":30}`)})
	if !result.OK || s.liveUntil.IsZero() {
		t.Fatalf("live did not start: %+v", result)
	}
	result = s.execute(labCommand{ID: labTestID, Kind: "live", Args: json.RawMessage(`{"seconds":0}`)})
	if !result.OK || !s.liveUntil.IsZero() {
		t.Fatalf("live stop: %+v", result)
	}
}

func TestLabShellOfflineAndTimeout(t *testing.T) {
	s := &labService{ctx: context.Background()}
	result := s.execute(labCommand{ID: labTestID, Kind: "shot"})
	if result.OK || result.Error != "shell_offline" {
		t.Fatalf("offline shell: %+v", result)
	}
	s.timeout = 40 * time.Millisecond
	_, _ = labTestShell(t, s)
	result = s.execute(labCommand{ID: labTestID, Kind: "shot"})
	if result.OK || result.Error != "shell_timeout" {
		t.Fatalf("unanswered connected shell: %+v", result)
	}
}

func TestLabProbeForwardsToShell(t *testing.T) {
	s := &labService{ctx: context.Background(), timeout: 2 * time.Second}
	shell, reader := labTestShell(t, s)
	finished := make(chan labAnswer, 1)
	go func() { finished <- s.execute(labCommand{ID: labTestID, Kind: "probe"}) }()
	frame := labReadRequest(t, shell, reader, "probe")
	if string(frame.Args) != "{}" {
		t.Fatalf("probe args = %s", frame.Args)
	}
	if err := writeFrame(shell, Frame{T: "lab-result", ID: labTestID, OK: true, Data: json.RawMessage(`{"elapsedMs":1}`)}); err != nil {
		t.Fatal(err)
	}
	select {
	case result := <-finished:
		if !result.OK {
			t.Fatalf("probe failed: %+v", result)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("probe did not complete")
	}
}

// labTestShell attaches a real local shell to the production IPCServer.
func labTestShell(t *testing.T, service *labService) (net.Conn, *bufio.Reader) {
	t.Helper()
	path := shortSocketPath(t)
	ctx, cancel := context.WithCancel(context.Background())
	t.Cleanup(cancel)
	ipc := &IPCServer{
		Path: path, Policy: AllowAnyForDev, BoardName: "Test board",
		Log:        slog.New(slog.NewTextHandler(io.Discard, nil)),
		OnLabFrame: service.onShell, OnLabHello: service.onHello,
	}
	service.ipc = ipc
	go func() { _ = ipc.Serve(ctx) }()
	var shell net.Conn
	var err error
	for i := 0; i < 100; i++ {
		shell, err = net.Dial("unix", path)
		if err == nil {
			break
		}
		time.Sleep(5 * time.Millisecond)
	}
	if err != nil {
		t.Fatalf("connecting fake shell: %v", err)
	}
	t.Cleanup(func() { _ = shell.Close() })
	if err := writeFrame(shell, Frame{T: "hello", ShellVersion: "0.176", Screen: "1920x1080"}); err != nil {
		t.Fatal(err)
	}
	reader := bufio.NewReader(shell)
	_ = shell.SetReadDeadline(time.Now().Add(2 * time.Second))
	if _, err := reader.ReadBytes('\n'); err != nil {
		t.Fatalf("fake shell welcome: %v", err)
	}
	for i := 0; i < 100 && !ipc.ReadyForLab(); i++ {
		time.Sleep(time.Millisecond)
	}
	if !ipc.ReadyForLab() {
		t.Fatal("shell hello was not acknowledged")
	}
	return shell, reader
}

func labTestCarrier(t *testing.T, handler func(*http.Request) (int, []byte, bool)) *LongPoll {
	t.Helper()
	key, err := identity.Generate(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	server := fakeLongPollServer(t, key, handler)
	t.Cleanup(server.Close)
	return newFakePoll(t, key, server)
}

func labReadRequest(t *testing.T, shell net.Conn, reader *bufio.Reader, kind string) Frame {
	t.Helper()
	_ = shell.SetReadDeadline(time.Now().Add(2 * time.Second))
	line, err := reader.ReadBytes('\n')
	if err != nil {
		t.Fatalf("reading lab request: %v", err)
	}
	var frame Frame
	if json.Unmarshal(line, &frame) != nil || frame.T != "lab" || frame.ID != labTestID || frame.Kind != kind || len(frame.Args) == 0 {
		t.Fatalf("incorrect IPC lab frame: %s", line)
	}
	return frame
}

func labResultWithJPEG(t *testing.T, shell net.Conn, jpeg []byte, split int) {
	t.Helper()
	if split <= 0 || split >= len(jpeg) {
		t.Fatal("invalid split")
	}
	parts := [][]byte{jpeg[:split], jpeg[split:]}
	for seq, part := range parts {
		if err := writeFrame(shell, Frame{T: "lab-shot", ID: labTestID, Seq: seq, Last: seq == 1, B64: base64.StdEncoding.EncodeToString(part)}); err != nil {
			t.Fatal(err)
		}
	}
	meta := json.RawMessage(`{"width":16,"height":9,"bytes":7}`)
	if err := writeFrame(shell, Frame{T: "lab-result", ID: labTestID, OK: true, Data: meta}); err != nil {
		t.Fatal(err)
	}
}

func TestLabShotReassemblesAndUploads(t *testing.T) {
	jpeg := []byte{0xff, 0xd8, 0xff, 0x11, 0x22, 0x33, 0x44}
	uploaded := make(chan []byte, 1)
	carrier := labTestCarrier(t, func(r *http.Request) (int, []byte, bool) {
		if r.URL.Path != "/v1/board/lab/shot" || r.URL.Query().Get("part") != "full" || r.URL.Query().Get("id") != labTestID {
			return 404, nil, true
		}
		if r.Header.Get(reqsign.HeaderBoard) != "board-id" || r.Header.Get(reqsign.HeaderSig) == "" {
			t.Error("shot upload is not signed")
		}
		body, _ := io.ReadAll(r.Body)
		uploaded <- body
		return http.StatusNoContent, nil, true
	})
	s := &labService{ctx: context.Background(), carrier: carrier}
	shell, reader := labTestShell(t, s)
	finished := make(chan labAnswer, 1)
	go func() { finished <- s.execute(labCommand{ID: labTestID, Kind: "shot"}) }()
	labReadRequest(t, shell, reader, "shot")
	labResultWithJPEG(t, shell, jpeg, 3)
	select {
	case got := <-uploaded:
		if !bytes.Equal(got, jpeg) {
			t.Fatalf("uploaded JPEG differs from the chunks: %v", got)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("shot never uploaded")
	}
	select {
	case result := <-finished:
		if !result.OK || !bytes.Contains(result.Data.(json.RawMessage), []byte(`"width":16`)) {
			t.Fatalf("capture metadata or result failed: %+v", result)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("shot never completed")
	}
}

func TestLabShotRejectsGapAndOversize(t *testing.T) {
	for _, tc := range []struct {
		name  string
		frame Frame
	}{
		{"seq gap", Frame{T: "lab-shot", ID: labTestID, Seq: 1, Last: true, B64: base64.StdEncoding.EncodeToString([]byte{0xff, 0xd8, 0xff})}},
		{"oversized base64", Frame{T: "lab-shot", ID: labTestID, Seq: 0, B64: strings.Repeat("A", labChunkMaxChars+1)}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			s := &labService{active: map[string]*labShellJob{labTestID: {kind: "shot", done: make(chan struct{})}}}
			s.onShell(tc.frame)
			job := s.active[labTestID]
			select {
			case <-job.done:
				if job.answer.Error != "bad_shot" || job.answer.OK {
					t.Fatalf("malformed shot accepted: %+v", job.answer)
				}
			default:
				t.Fatal("bad shot did not stop")
			}
		})
	}
	// A 4 MiB shot assembled from individually valid chunks must also fail.
	s := &labService{active: map[string]*labShellJob{labTestID: {kind: "shot", done: make(chan struct{})}}}
	chunk := bytes.Repeat([]byte{1}, 32<<10)
	for seq := 0; seq < 129; seq++ {
		s.onShell(Frame{T: "lab-shot", ID: labTestID, Seq: seq, B64: base64.StdEncoding.EncodeToString(chunk)})
	}
	if got := s.active[labTestID].answer.Error; got != "bad_shot" {
		t.Fatalf("aggregate shot exceeded 4 MiB without rejection: %q", got)
	}
}

func TestLabLiveSchedulesEveryThreeSeconds(t *testing.T) {
	var nanos atomic.Int64
	nanos.Store(time.Unix(1_800_000_000, 0).UnixNano())
	now := func() time.Time { return time.Unix(0, nanos.Load()) }
	uploaded := make(chan struct{}, 3)
	carrier := labTestCarrier(t, func(r *http.Request) (int, []byte, bool) {
		if r.URL.Path == "/v1/board/lab/shot" && r.URL.Query().Get("part") == "live" {
			uploaded <- struct{}{}
			return 204, nil, true
		}
		return 404, nil, true
	})
	s := &labService{ctx: context.Background(), carrier: carrier, now: now}
	shell, reader := labTestShell(t, s)
	s.execute(labCommand{ID: labTestID, Kind: "live", Args: json.RawMessage(`{"seconds":30}`)})
	for i := 0; i < 2; i++ {
		nanos.Add(int64(3 * time.Second))
		s.tick()
		s.tick() // a second outstanding frame must not be requested
		labReadRequest(t, shell, reader, "frame")
		labResultWithJPEG(t, shell, []byte{0xff, 0xd8, 0xff, 1, 2, 3, 4}, 3)
		select {
		case <-uploaded:
		case <-time.After(3 * time.Second):
			t.Fatal("live frame not uploaded")
		}
		deadline := time.Now().Add(2 * time.Second)
		for labIsFrameBusy(s) && time.Now().Before(deadline) {
			time.Sleep(time.Millisecond)
		}
	}
	nanos.Add(int64(2 * time.Second))
	s.tick()
	if labIsFrameBusy(s) {
		t.Fatal("frame was requested before another 3 seconds passed")
	}
}

func labIsFrameBusy(s *labService) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.liveBusy
}

func TestLabResentIdRunsOnce(t *testing.T) {
	posted := make(chan struct{}, 2)
	carrier := labTestCarrier(t, func(r *http.Request) (int, []byte, bool) {
		if r.URL.Path == "/v1/board/lab/result" {
			posted <- struct{}{}
			return 204, nil, true
		}
		return 404, nil, true
	})
	var executions atomic.Int32
	s := &labService{ctx: context.Background(), carrier: carrier, runSelftest: func() { executions.Add(1) }}
	cmd := labCommand{ID: labTestID, Kind: "selftest"}
	s.submit(cmd)
	s.submit(cmd)
	for i := 0; i < 2; i++ {
		select {
		case <-posted:
		case <-time.After(3 * time.Second):
			t.Fatal("resent command did not receive a result")
		}
	}
	if executions.Load() != 1 {
		t.Fatalf("resent id executed %d times", executions.Load())
	}
}

func TestLabVerifiedPollDelivery(t *testing.T) {
	for _, signed := range []bool{true, false} {
		t.Run(map[bool]string{true: "signed", false: "unsigned"}[signed], func(t *testing.T) {
			seen := make(chan []json.RawMessage, 1)
			carrier := labTestCarrier(t, func(r *http.Request) (int, []byte, bool) {
				if r.URL.Path != "/v1/board/poll" || r.URL.Query().Get("lab") != "1" {
					t.Errorf("lab query missing: %s", r.URL.RequestURI())
				}
				return 200, []byte(`{"cursor":0,"envelopes":[],"lab":[{"id":"abcdefghijklmnopqrstuv","kind":"info","args":{}}]}`), signed
			})
			carrier.OnLab = func(raw []json.RawMessage) { seen <- raw }
			_, err := carrier.Receive(context.Background())
			if signed {
				if err != nil {
					t.Fatal(err)
				}
				select {
				case cmds := <-seen:
					if len(cmds) != 1 || !bytes.Contains(cmds[0], []byte(`"kind":"info"`)) {
						t.Fatalf("wrong command after verified poll: %s", cmds)
					}
				default:
					t.Fatal("verified lab poll was not delivered")
				}
			} else {
				if err == nil {
					t.Fatal("unsigned poll accepted")
				}
				select {
				case <-seen:
					t.Fatal("untrusted lab command dispatched")
				default:
				}
			}
		})
	}
}
