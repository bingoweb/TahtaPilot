package server

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func TestSignedPollSelftestRequestFromFile(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PollHold = time.Millisecond
	read := func(uri string) protocol.PollResponse {
		t.Helper()
		*clock = clock.Add(time.Second)
		w := pollSigned(t, s, id, board, *clock, "GET", uri, nil)
		if w.Code != 200 {
			t.Fatalf("poll %s: %d %s", uri, w.Code, w.Body.String())
		}
		verifyPollSigned(t, s, id, board, "GET", uri, *clock, nil, w)
		var result protocol.PollResponse
		if err := json.Unmarshal(w.Body.Bytes(), &result); err != nil {
			t.Fatal(err)
		}
		if uri == "/v1/board/poll?cursor=0&model=2" && strings.Contains(w.Body.String(), "selftest") {
			t.Fatalf("legacy poll exposed selftest request: %s", w.Body.String())
		}
		return result
	}
	uri := "/v1/board/poll?cursor=0&clock=1&model=2"
	if result := read(uri); result.Selftest != 0 {
		t.Fatalf("selftest present without request file: %+v", result)
	}
	path := filepath.Join(filepath.Dir(s.cfg.DBPath), "selftest-request")
	if err := os.WriteFile(path, nil, 0600); err != nil {
		t.Fatal(err)
	}
	mtime := time.Unix(1793394001, 0)
	if err := os.Chtimes(path, mtime, mtime); err != nil {
		t.Fatal(err)
	}
	if result := read(uri); result.Selftest != mtime.Unix() {
		t.Fatalf("selftest token = %d, want %d", result.Selftest, mtime.Unix())
	}
	if result := read("/v1/board/poll?cursor=0&model=2"); result.Selftest != 0 {
		t.Fatalf("legacy poll token = %+v", result)
	}
}
