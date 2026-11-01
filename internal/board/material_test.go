package board

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

const materialTestID = "AAAAAAAAAAAAAAAAAAAAAA"

type materialTestShell struct {
	linkTestShell
	muGot sync.Mutex
	got   []protocol.Envelope
}

func (s *materialTestShell) ForwardIntent(origin string, raw json.RawMessage) error {
	if origin != "system" {
		return fmt.Errorf("unexpected origin %s", origin)
	}
	env, err := protocol.Decode(raw)
	if err != nil {
		return err
	}
	s.muGot.Lock()
	s.got = append(s.got, *env)
	s.muGot.Unlock()
	return nil
}

func (s *materialTestShell) states(t *testing.T) []string {
	t.Helper()
	s.muGot.Lock()
	defer s.muGot.Unlock()
	var result []string
	for _, env := range s.got {
		if env.Kind != protocol.KindIntent || env.Type != "system.material" || env.BaseRev == nil || *env.BaseRev != 0 {
			t.Fatalf("unexpected shell envelope %+v", env)
		}
		var args struct{ Status string }
		if err := json.Unmarshal(env.Args, &args); err != nil {
			t.Fatal(err)
		}
		result = append(result, args.Status)
	}
	return result
}

func materialNoticeFor(data []byte, ext string) materialNotice {
	sum := sha256.Sum256(data)
	return materialNotice{MaterialID: materialTestID, Ext: ext, Size: int64(len(data)), SHA256: hex.EncodeToString(sum[:])}
}

func materialFixture(t *testing.T, data []byte, handler func(http.ResponseWriter, *http.Request)) (*materialQueue, *materialTestShell, func()) {
	t.Helper()
	key, err := identity.Generate(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	boardKey, err := identity.Generate(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/healthz" {
			_, _ = io.WriteString(w, `{"ok":true,"product":"tahtapilot"}`)
			return
		}
		if err := reqsign.Verify(boardKey.Public, r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderTime), r.Header.Get(reqsign.HeaderSig), nil, time.Now()); err != nil {
			t.Errorf("unsigned download: %v", err)
		}
		if r.Header.Get(reqsign.HeaderBoard) != "board-id" {
			t.Errorf("missing board identity")
		}
		if r.URL.Path != "/v1/board/material/"+materialTestID {
			t.Errorf("unexpected route %s", r.URL.Path)
		}
		handler(w, r)
	}))
	l := newFakePoll(t, key, srv)
	l.Identity = boardKey
	shell := &materialTestShell{}
	m := &materialQueue{vault: filepath.Join(t.TempDir(), "vault"), transport: l, shell: shell,
		sleep: func(ctx context.Context, _ time.Duration) bool { return ctx.Err() == nil }}
	return m, shell, srv.Close
}

func TestMaterialMOVMediaMapping(t *testing.T) {
	media, finalExt, ok := materialMedia("mov")
	if !ok || media != "video" || finalExt != "mov" {
		t.Fatalf("MOV media mapping = %q, %q, %t", media, finalExt, ok)
	}
}

func TestMaterialDownloadsVerifiesAndReady(t *testing.T) {
	data := []byte("%PDF-1.7\nmaterial payload")
	var requests atomic.Int32
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, _ *http.Request) {
		requests.Add(1)
		_, _ = w.Write(data)
	})
	defer closeServer()
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); err != nil {
		t.Fatal(err)
	}
	if got := s.states(t); fmt.Sprint(got) != "[downloading ready]" {
		t.Fatalf("states %v", got)
	}
	path := filepath.Join(m.vault, materialTestID+".pdf")
	got, err := os.ReadFile(path)
	if err != nil || !bytes.Equal(got, data) {
		t.Fatalf("vault file = %q, err=%v", got, err)
	}
	if runtime.GOOS != "windows" {
		info, err := os.Stat(path)
		if err != nil || info.Mode().Perm() != 0o644 {
			t.Fatalf("vault mode = %v, err=%v", info.Mode().Perm(), err)
		}
	}
	if requests.Load() != 1 {
		t.Fatalf("requests %d", requests.Load())
	}
}

func TestMaterialSweepFailureStillNotifiesReady(t *testing.T) {
	data := []byte("%PDF-1.7\nmaterial payload")
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write(data)
	})
	defer closeServer()
	original := sweepVaultFunc
	called := false
	sweepVaultFunc = func(dir string, _ time.Time) error {
		called = true
		if dir != m.vault {
			t.Fatalf("wrong vault: %s", dir)
		}
		return errors.New("injected vault sweep failure")
	}
	t.Cleanup(func() { sweepVaultFunc = original })
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); err != nil {
		t.Fatalf("successful PDF upload failed on cleanup: %v", err)
	}
	if !called {
		t.Fatal("vault sweep was not called")
	}
	if got := s.states(t); fmt.Sprint(got) != "[downloading ready]" {
		t.Fatalf("states %v", got)
	}
	got, err := os.ReadFile(filepath.Join(m.vault, materialTestID+".pdf"))
	if err != nil || !bytes.Equal(got, data) {
		t.Fatalf("ready material not retained: %q, %v", got, err)
	}
}

func TestMaterialResumesAfterCut(t *testing.T) {
	data := bytes.Repeat([]byte("a"), 16384)
	var requests atomic.Int32
	var resumed atomic.Bool
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, r *http.Request) {
		if requests.Add(1) == 1 {
			w.Header().Set("Content-Length", fmt.Sprint(len(data)))
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write(data[:len(data)/2])
			w.(http.Flusher).Flush()
			conn, _, err := w.(http.Hijacker).Hijack()
			if err == nil {
				_ = conn.Close()
			}
			return
		}
		if r.Header.Get("Range") == fmt.Sprintf("bytes=%d-", len(data)/2) {
			resumed.Store(true)
		}
		w.Header().Set("Content-Range", fmt.Sprintf("bytes %d-%d/%d", len(data)/2, len(data)-1, len(data)))
		w.WriteHeader(http.StatusPartialContent)
		_, _ = w.Write(data[len(data)/2:])
	})
	defer closeServer()
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); err != nil {
		t.Fatal(err)
	}
	if !resumed.Load() || requests.Load() != 2 {
		t.Fatalf("requests=%d resumed=%v", requests.Load(), resumed.Load())
	}
	got, err := os.ReadFile(filepath.Join(m.vault, materialTestID+".pdf"))
	if err != nil || !bytes.Equal(got, data) {
		t.Fatalf("resumed download incorrect: %v", err)
	}
	if fmt.Sprint(s.states(t)) != "[downloading ready]" {
		t.Fatalf("states %v", s.states(t))
	}
}

func TestMaterialChecksumMismatch(t *testing.T) {
	data := []byte("%PDF-1.7\ncontent")
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write(data)
	})
	defer closeServer()
	notice := materialNoticeFor(data, "pdf")
	notice.SHA256 = strings.Repeat("0", 64)
	if err := m.process(context.Background(), notice); err == nil {
		t.Fatal("expected checksum error")
	}
	if fmt.Sprint(s.states(t)) != "[downloading failed]" {
		t.Fatalf("states %v", s.states(t))
	}
	if _, err := os.Stat(filepath.Join(m.vault, materialTestID+".pdf")); !os.IsNotExist(err) {
		t.Fatalf("bad file retained: %v", err)
	}
}

func TestMaterialSizeMismatch(t *testing.T) {
	full := []byte("%PDF-1.7\ncomplete payload")
	m, s, closeServer := materialFixture(t, full, func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write(full[:len(full)-5])
	})
	defer closeServer()
	if err := m.process(context.Background(), materialNoticeFor(full, "pdf")); !errors.Is(err, errMaterialChecksum) {
		t.Fatalf("size mismatch error = %v", err)
	}
	if fmt.Sprint(s.states(t)) != "[downloading failed]" {
		t.Fatalf("states %v", s.states(t))
	}
	if _, err := os.Stat(filepath.Join(m.vault, ".part", materialTestID)); !os.IsNotExist(err) {
		t.Fatalf("size mismatch left a partial file: %v", err)
	}
}

func TestMaterialDownload404Stops(t *testing.T) {
	var requests atomic.Int32
	data := []byte("%PDF-1.7\nmissing")
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, _ *http.Request) {
		requests.Add(1)
		w.WriteHeader(http.StatusNotFound)
	})
	defer closeServer()
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); !errors.Is(err, errMaterialDownload) {
		t.Fatalf("404 error = %v", err)
	}
	if requests.Load() != 1 || fmt.Sprint(s.states(t)) != "[downloading failed]" {
		t.Fatalf("requests=%d states=%v", requests.Load(), s.states(t))
	}
}

func TestMaterialRestartsWhenRangeIsIgnored(t *testing.T) {
	data := bytes.Repeat([]byte("x"), 12000)
	var requests atomic.Int32
	m, _, closeServer := materialFixture(t, data, func(w http.ResponseWriter, r *http.Request) {
		if requests.Add(1) == 1 {
			w.Header().Set("Content-Length", fmt.Sprint(len(data)))
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write(data[:len(data)/2])
			w.(http.Flusher).Flush()
			conn, _, err := w.(http.Hijacker).Hijack()
			if err == nil {
				_ = conn.Close()
			}
			return
		}
		if r.Header.Get("Range") == "" {
			t.Error("expected a resumed request")
		}
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write(data)
	})
	defer closeServer()
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); err != nil {
		t.Fatal(err)
	}
	got, err := os.ReadFile(filepath.Join(m.vault, materialTestID+".pdf"))
	if err != nil || !bytes.Equal(got, data) {
		t.Fatalf("restart from zero failed: %v", err)
	}
}

func TestMaterialAlreadyInVault(t *testing.T) {
	data := []byte("%PDF-1.7\ncache")
	var requests atomic.Int32
	m, s, closeServer := materialFixture(t, data, func(w http.ResponseWriter, _ *http.Request) {
		requests.Add(1)
		w.WriteHeader(http.StatusInternalServerError)
	})
	defer closeServer()
	if err := os.MkdirAll(m.vault, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(m.vault, materialTestID+".pdf"), data, 0o644); err != nil {
		t.Fatal(err)
	}
	if err := m.process(context.Background(), materialNoticeFor(data, "pdf")); err != nil {
		t.Fatal(err)
	}
	if requests.Load() != 0 || fmt.Sprint(s.states(t)) != "[ready]" {
		t.Fatalf("download attempts=%d states=%v", requests.Load(), s.states(t))
	}
}

func TestMaterialNotForwardedToShell(t *testing.T) {
	s := &linkTestShell{}
	l := newLinkTest(s)
	l.materials = &materialQueue{pending: make(chan materialNotice, 8)}
	notice := materialNoticeFor([]byte("test"), "pdf")
	args, _ := json.Marshal(notice)
	rev := int64(0)
	env := protocol.Envelope{V: 1, Kind: protocol.KindIntent, ID: "abcdefghijklmnop", Type: "system.incoming", BaseRev: &rev, Args: args}
	l.deliver(context.Background(), []protocol.Envelope{env})
	if len(s.forward) != 0 || len(l.materials.pending) != 1 {
		t.Fatalf("incoming sent to shell: origins=%v waiting=%d", s.forward, len(l.materials.pending))
	}
}

func TestMaterialQueueOverflowReportsFailure(t *testing.T) {
	s := &materialTestShell{}
	m := &materialQueue{shell: s, pending: make(chan materialNotice, materialQueueSize)}
	n := materialNoticeFor([]byte("material"), "pdf")
	for i := 0; i <= materialQueueSize; i++ {
		m.enqueue(context.Background(), n)
	}
	if len(m.pending) != materialQueueSize {
		t.Fatalf("pending=%d", len(m.pending))
	}
	deadline := time.Now().Add(2 * time.Second)
	for {
		s.muGot.Lock()
		count := len(s.got)
		s.muGot.Unlock()
		if count != 0 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("queue overflow did not report failure")
		}
		time.Sleep(time.Millisecond)
	}
	if fmt.Sprint(s.states(t)) != "[failed]" {
		t.Fatalf("overflow states %v", s.states(t))
	}
}

func TestMaterialOfflineRetriesBounded(t *testing.T) {
	s := &linkTestShell{offline: true}
	m := &materialQueue{shell: s, sleep: func(ctx context.Context, _ time.Duration) bool { return ctx.Err() == nil }}
	if err := m.notify(context.Background(), materialTestID, "ready", "", "pdf"); !errors.Is(err, ErrShellOffline) {
		t.Fatalf("offline notification error = %v", err)
	}
	if len(s.forward) != materialShellRetries+1 {
		t.Fatalf("forward attempts = %d", len(s.forward))
	}
}

func TestVaultSweep(t *testing.T) {
	dir := t.TempDir()
	now := time.Now()
	create := func(id string, size int64, age time.Duration) string {
		path := filepath.Join(dir, id+".pdf")
		f, err := os.Create(path)
		if err != nil {
			t.Fatal(err)
		}
		if err := f.Truncate(size); err != nil {
			t.Fatal(err)
		}
		_ = f.Close()
		if err := os.Chtimes(path, now.Add(-age), now.Add(-age)); err != nil {
			t.Fatal(err)
		}
		return path
	}
	expired := create("expired", 100, 8*24*time.Hour)
	oldest := create("older", 1024*1024*1024+1, 2*time.Hour)
	newest := create("newer", 1024*1024*1024+1, time.Hour)
	if err := sweepVault(dir, now); err != nil {
		t.Fatal(err)
	}
	for _, removed := range []string{expired, oldest} {
		if _, err := os.Stat(removed); !os.IsNotExist(err) {
			t.Fatalf("should remove %s: %v", removed, err)
		}
	}
	if _, err := os.Stat(newest); err != nil {
		t.Fatalf("newest file missing: %v", err)
	}
}
