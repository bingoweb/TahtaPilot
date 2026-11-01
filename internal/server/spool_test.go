package server

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/coder/websocket"
	"github.com/taylansoylu/tahtapilot/internal/identity"
	"github.com/taylansoylu/tahtapilot/internal/protocol"
	"github.com/taylansoylu/tahtapilot/internal/reqsign"
)

func uploadConnected(t *testing.T) (controllerTestFixture, *websocket.Conn) {
	t.Helper()
	f := newControllerTestFixture(t)
	key := controllerTestKey(t)
	controllerTestDevice(t, f, key, "Test phone")
	c := controllerTestDial(t, f)
	controllerTestAuth(t, c, key, false)
	controllerTestReady(t, c)
	return f, c
}

func uploadSum(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

func offerFile(t *testing.T, c *websocket.Conn, ext string, data []byte, sha string, size int64) map[string]json.RawMessage {
	t.Helper()
	controllerTestSend(t, c, map[string]any{"t": "upload", "ext": ext, "size": size, "sha256": sha})
	return controllerTestRead(t, c)
}

func ticketURL(t *testing.T, f controllerTestFixture, reply map[string]json.RawMessage) string {
	t.Helper()
	controllerTestType(t, reply, "upload-ticket")
	var url string
	if err := json.Unmarshal(reply["url"], &url); err != nil || !strings.HasPrefix(url, "/v1/transfer/") {
		t.Fatalf("bad upload ticket: %v %v", reply, err)
	}
	return f.http.URL + url
}

func putFile(t *testing.T, url string, data []byte) *http.Response {
	t.Helper()
	req, err := http.NewRequest(http.MethodPut, url, bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	r, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = r.Body.Close() })
	return r
}

func TestUploadTicketAndPut(t *testing.T) {
	f, c := uploadConnected(t)
	data := []byte("%PDF-1.7\nLesson document")
	reply := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	url := ticketURL(t, f, reply)
	var id string
	if err := json.Unmarshal(reply["materialId"], &id); err != nil || !validPairingID(id) {
		t.Fatalf("bad material ID: %v %v", reply, err)
	}
	res := putFile(t, url, data)
	if res.StatusCode != http.StatusCreated {
		body, _ := io.ReadAll(res.Body)
		t.Fatalf("PUT = %d %s", res.StatusCode, body)
	}
	var result struct {
		MaterialID string `json:"materialId"`
	}
	if err := json.NewDecoder(res.Body).Decode(&result); err != nil || result.MaterialID != id {
		t.Fatalf("upload response: %+v %v", result, err)
	}
	items := leaseTestEnvelopes(t, f.server, f.board)
	last := items[len(items)-1]
	if last.Type != "system.incoming" {
		t.Fatalf("expected system.incoming, got %+v", last)
	}
	var args struct {
		MaterialID string `json:"materialId"`
		Ext        string `json:"ext"`
		Size       int64  `json:"size"`
		SHA256     string `json:"sha256"`
	}
	if err := json.Unmarshal(last.Args, &args); err != nil || args.MaterialID != id || args.Ext != "pdf" || args.Size != int64(len(data)) || args.SHA256 != uploadSum(data) {
		t.Fatalf("wrong queue notice: %+v %v", args, err)
	}
}

func TestUploadRejects(t *testing.T) {
	f, c := uploadConnected(t)
	valid := []byte("%PDF-1.7\nvalid")
	first := offerFile(t, c, "pdf", valid, uploadSum(valid), int64(len(valid)))
	url := ticketURL(t, f, first)
	if got := putFile(t, url, valid).StatusCode; got != http.StatusCreated {
		t.Fatalf("first upload: %d", got)
	}
	if got := putFile(t, url, valid).StatusCode; got != http.StatusGone {
		t.Fatalf("used ticket: %d", got)
	}
	for _, tc := range []struct {
		name string
		data []byte
		ext  string
		size int64
		hash string
		want int
	}{
		{"size", []byte("%PDF-1.7\nsmall"), "pdf", 25, uploadSum([]byte("%PDF-1.7\nsmall")), http.StatusBadRequest},
		{"signature", []byte("\x89PNG\r\n\x1a\nimage"), "pdf", 15, uploadSum([]byte("\x89PNG\r\n\x1a\nimage")), http.StatusUnsupportedMediaType},
		{"checksum", []byte("%PDF-1.7\nchanged"), "pdf", 16, strings.Repeat("a", 64), http.StatusUnprocessableEntity},
	} {
		t.Run(tc.name, func(t *testing.T) {
			size := tc.size
			if tc.name != "size" {
				size = int64(len(tc.data))
			}
			reply := offerFile(t, c, tc.ext, tc.data, tc.hash, size)
			url := ticketURL(t, f, reply)
			if got := putFile(t, url, tc.data).StatusCode; got != tc.want {
				t.Fatalf("PUT = %d, want %d", got, tc.want)
			}
			if matches, err := filepath.Glob(filepath.Join(f.server.spool.dir, "*.part")); err != nil || len(matches) != 0 {
				t.Fatalf("orphan .part files: %v, %v", matches, err)
			}
		})
	}
	bad := offerFile(t, c, "exe", valid, uploadSum(valid), int64(len(valid)))
	controllerTestType(t, bad, "upload-error")
	if string(bad["code"]) != `"bad_request"` {
		t.Fatalf("unsupported ext: %v", bad)
	}
}

func TestUploadDedup(t *testing.T) {
	f, c := uploadConnected(t)
	data := []byte("%PDF-1.7\nreuse")
	first := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	url := ticketURL(t, f, first)
	if got := putFile(t, url, data).StatusCode; got != http.StatusCreated {
		t.Fatalf("PUT = %d", got)
	}
	before := len(leaseTestEnvelopes(t, f.server, f.board))
	second := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	controllerTestType(t, second, "upload-dedup")
	if string(second["materialId"]) != string(first["materialId"]) {
		t.Fatalf("dedup chose a different material: %v vs %v", second, first)
	}
	items := leaseTestEnvelopes(t, f.server, f.board)
	if len(items) != before+1 || items[len(items)-1].Type != "system.incoming" {
		t.Fatalf("dedup did not re-notify the board: %+v", items)
	}
}

func spoolEvictionFixture(t *testing.T, age time.Duration) (*materialSpool, string) {
	t.Helper()
	now := time.Date(2026, 11, 1, 12, 0, 0, 0, time.UTC)
	sp, err := newMaterialSpool(t.TempDir(), func() time.Time { return now })
	if err != nil {
		t.Fatal(err)
	}
	board := strings.Repeat("a", 64)
	id := strings.Repeat("A", 22)
	dir := filepath.Join(sp.dir, board[:16])
	if err := os.MkdirAll(dir, 0700); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(dir, id+".pdf")
	if err := os.WriteFile(path, []byte("%PDF-1.7\n"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.Truncate(path, spoolFileMaxBytes); err != nil {
		t.Fatal(err)
	}
	sp.items[id] = spoolFile{
		board: board[:16], materialID: id, ext: "pdf", size: spoolFileMaxBytes,
		sha256: uploadSum([]byte(id)), created: now.Add(-age),
	}
	for i := 0; i < 10; i++ {
		owner := strings.Repeat(string(rune('c'+i)), 64)
		if _, err := sp.offer(owner, "device", "pdf", spoolFileMaxBytes, uploadSum([]byte(owner))); err != nil {
			t.Fatalf("reserve %d: %v", i, err)
		}
	}
	return sp, path
}

func TestSpoolOfferDoesNotEvictFreshFiles(t *testing.T) {
	sp, path := spoolEvictionFixture(t, 10*time.Minute)
	board := strings.Repeat("b", 64)
	if _, err := sp.offer(board, "device", "pdf", spoolFileMaxBytes, uploadSum([]byte(board))); err != errSpoolFull {
		t.Fatalf("fresh material should be protected by spool_full: %v", err)
	}
	if _, err := os.Stat(path); err != nil {
		t.Fatalf("fresh material was evicted: %v", err)
	}
	if _, ok := sp.items[strings.Repeat("A", 22)]; !ok {
		t.Fatal("fresh material disappeared from spool inventory")
	}
}

func TestSpoolOfferEvictsOldFiles(t *testing.T) {
	sp, path := spoolEvictionFixture(t, 20*time.Minute)
	board := strings.Repeat("b", 64)
	offer, err := sp.offer(board, "device", "pdf", spoolFileMaxBytes, uploadSum([]byte(board)))
	if err != nil || offer.kind != "ticket" {
		t.Fatalf("old material should make room for a ticket: offer=%+v err=%v", offer, err)
	}
	if _, err := os.Stat(path); !os.IsNotExist(err) {
		t.Fatalf("old material was not evicted: %v", err)
	}
	if _, ok := sp.items[strings.Repeat("A", 22)]; ok {
		t.Fatal("old material remained in spool inventory")
	}
}

func TestSpoolLimitsAndSweep(t *testing.T) {
	now := time.Date(2026, 10, 30, 12, 0, 0, 0, time.UTC)
	sp, err := newMaterialSpool(t.TempDir(), func() time.Time { return now })
	if err != nil {
		t.Fatal(err)
	}
	board := strings.Repeat("a", 64)
	old := now.Add(-9 * time.Hour)
	addSparse := func(id, ext, owner string, size int64, at time.Time) {
		t.Helper()
		dir := filepath.Join(sp.dir, owner[:16])
		if err := os.MkdirAll(dir, 0700); err != nil {
			t.Fatal(err)
		}
		file := filepath.Join(dir, id+"."+ext)
		if err := os.WriteFile(file, []byte("%PDF-"), 0600); err != nil {
			t.Fatal(err)
		}
		if err := os.Truncate(file, size); err != nil {
			t.Fatal(err)
		}
		sp.items[id] = spoolFile{board: owner[:16], materialID: id, ext: ext, size: size, sha256: uploadSum([]byte(id)), created: at}
	}
	id1 := "AAAAAAAAAAAAAAAAAAAAAA"
	addSparse(id1, "pdf", board, 10, old)
	sp.sweep()
	if _, err := os.Stat(filepath.Join(sp.dir, board[:16], id1+".pdf")); !os.IsNotExist(err) {
		t.Fatalf("file older than 8 h remains: %v", err)
	}
	for i := 0; i < 5; i++ {
		owner := strings.Repeat(string(rune('b'+i)), 64)
		id := strings.Repeat(string(rune('B'+i)), 22)
		addSparse(id, "pdf", owner, 250*1024*1024, now.Add(-time.Hour+time.Duration(i)*time.Minute))
	}
	sp.sweep()
	var total int64
	for _, item := range sp.items {
		total += item.size
	}
	if total > spoolTotalMaxBytes {
		t.Fatalf("global spool exceeded 1 GiB: %d", total)
	}
	if _, ok := sp.items[strings.Repeat("B", 22)]; ok {
		t.Fatal("oldest material should be evicted at the global limit")
	}
	if _, err := sp.offer(board, "device1", "pdf", 90*1024*1024, strings.Repeat("1", 64)); err != nil {
		t.Fatal(err)
	}
	// Two active ticket reservations and one stored file must count toward the board cap.
	if _, err := sp.offer(board, "device2", "pdf", 90*1024*1024, strings.Repeat("2", 64)); err != nil {
		t.Fatal(err)
	}
	if _, err := sp.offer(board, "device3", "pdf", 90*1024*1024, strings.Repeat("3", 64)); err != nil {
		t.Fatal(err)
	}
	if _, err := sp.offer(board, "device4", "pdf", 40*1024*1024, strings.Repeat("4", 64)); err != errSpoolFull {
		t.Fatalf("board cap error: %v", err)
	}
	reservations, err := newMaterialSpool(t.TempDir(), func() time.Time { return now })
	if err != nil {
		t.Fatal(err)
	}
	for i := 0; i < 11; i++ {
		owner := strings.Repeat(string(rune('a'+i)), 64)
		if _, err := reservations.offer(owner, "device", "pdf", spoolFileMaxBytes, uploadSum([]byte(owner))); err != nil {
			t.Fatalf("reserve %d: %v", i, err)
		}
	}
	if _, err := reservations.offer(strings.Repeat("z", 64), "device", "pdf", spoolFileMaxBytes, strings.Repeat("f", 64)); err != errSpoolFull {
		t.Fatalf("global cap with no evictable files: %v", err)
	}
}

func TestUploadTicketExpiryAndBusy(t *testing.T) {
	f, c := uploadConnected(t)
	data := []byte("%PDF-1.7\nexpiry")
	reply := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	url := ticketURL(t, f, reply)
	*f.clock = f.clock.Add(6 * time.Minute)
	if got := putFile(t, url, data).StatusCode; got != http.StatusGone {
		t.Fatalf("expired ticket HTTP status = %d", got)
	}
	sp := f.server.spool
	a, err := sp.offer(f.board, "same-device", "pdf", 10, strings.Repeat("a", 64))
	if err != nil {
		t.Fatal(err)
	}
	b, err := sp.offer(f.board, "same-device", "pdf", 11, strings.Repeat("b", 64))
	if err != nil {
		t.Fatal(err)
	}
	claimed, err := sp.consumeTicket(a.token)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := sp.consumeTicket(b.token); err != errUploadBusy {
		t.Fatalf("parallel upload must be busy: %v", err)
	}
	sp.release(claimed)
	if _, err := sp.consumeTicket(b.token); err != nil {
		t.Fatalf("second ticket must remain usable: %v", err)
	}
}

func TestSpoolFullAtUploadPut(t *testing.T) {
	f, c := uploadConnected(t)
	data := []byte("%PDF-1.7\nfull")
	reply := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	url := ticketURL(t, f, reply)
	id := "CCCCCCCCCCCCCCCCCCCCCC"
	dir := filepath.Join(f.server.spool.dir, f.board[:16])
	if err := os.MkdirAll(dir, 0700); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(dir, id+".pdf")
	if err := os.WriteFile(path, []byte("%PDF-"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.Truncate(path, spoolBoardMaxBytes); err != nil {
		t.Fatal(err)
	}
	f.server.spool.mu.Lock()
	f.server.spool.items[id] = spoolFile{
		board: f.board[:16], materialID: id, ext: "pdf", size: spoolBoardMaxBytes,
		sha256: uploadSum([]byte(id)), created: f.server.now(),
	}
	f.server.spool.mu.Unlock()
	r := putFile(t, url, data)
	if r.StatusCode != http.StatusInsufficientStorage {
		t.Fatalf("spool cap after ticket issue = %d, want 507", r.StatusCode)
	}
	if files, _ := filepath.Glob(filepath.Join(f.server.spool.dir, "*.part")); len(files) > 0 {
		t.Fatalf("temporary file retained after 507: %v", files)
	}
}

func signedMaterial(id *identity.Identity, board string, at time.Time, material string) *http.Request {
	req := httptest.NewRequest(http.MethodGet, "/v1/board/material/"+material, nil)
	ts, sig := reqsign.Sign(id.Private, req.Method, req.URL.RequestURI(), at, nil)
	req.Header.Set(reqsign.HeaderBoard, board)
	req.Header.Set(reqsign.HeaderTime, ts)
	req.Header.Set(reqsign.HeaderSig, sig)
	return req
}

func TestBoardMaterialDownload(t *testing.T) {
	s, key, board, clock := authFixture(t)
	data := []byte("%PDF-1.7\nrange-test-material")
	offer, err := s.spool.offer(board, "test-device", "pdf", int64(len(data)), uploadSum(data))
	if err != nil {
		t.Fatal(err)
	}
	ticket, err := s.spool.consumeTicket(offer.token)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(s.spool.dir, ticket.materialID+".part")
	if err := os.WriteFile(path, data, 0600); err != nil {
		t.Fatal(err)
	}
	if err := s.spool.complete(ticket, path); err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		rangeHeader string
		want        int
		body        string
	}{
		{"", http.StatusOK, string(data)},
		{"bytes=10-19", http.StatusPartialContent, string(data[10:20])},
	} {
		*clock = clock.Add(time.Second)
		req := signedMaterial(key, board, *clock, offer.materialID)
		if tc.rangeHeader != "" {
			req.Header.Set("Range", tc.rangeHeader)
		}
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, req)
		if w.Code != tc.want || w.Body.String() != tc.body || w.Header().Get("Cache-Control") != "no-store" {
			t.Fatalf("download %q: status=%d body=%q headers=%v", tc.rangeHeader, w.Code, w.Body.String(), w.Header())
		}
		if w.Header().Get("Content-Type") != "application/octet-stream" ||
			w.Header().Get("Accept-Ranges") != "bytes" {
			t.Fatalf("download headers: %v", w.Header())
		}
		if tc.rangeHeader != "" && w.Header().Get("Content-Range") != "bytes 10-19/28" {
			t.Fatalf("wrong range response: %v", w.Header())
		}
	}
	another, err := identity.Generate(*clock)
	if err != nil {
		t.Fatal(err)
	}
	res := enroll(t, s, protocol.EnrollmentRequest{ActivationCode: s.cfg.ActivationCode, PublicKey: another.PublicKeyBase64(), Name: "Other"}, "203.0.113.40")
	if res.Code != http.StatusOK {
		t.Fatalf("second board enroll: %d %s", res.Code, res.Body.String())
	}
	var newBoard struct {
		BoardID string `json:"boardId"`
	}
	if err := json.Unmarshal(res.Body.Bytes(), &newBoard); err != nil {
		t.Fatal(err)
	}
	w := httptest.NewRecorder()
	s.Handler().ServeHTTP(w, signedMaterial(another, newBoard.BoardID, *clock, offer.materialID))
	if w.Code != http.StatusNotFound {
		t.Fatalf("cross-board material read = %d", w.Code)
	}
	w = httptest.NewRecorder()
	s.Handler().ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/v1/board/material/"+offer.materialID, nil))
	if w.Code != http.StatusUnauthorized {
		t.Fatalf("unsigned material read = %d", w.Code)
	}
}

func TestSpoolRestartRestoresDedup(t *testing.T) {
	f, c := uploadConnected(t)
	data := []byte("%PDF-1.7\npersistent-index")
	reply := offerFile(t, c, "pdf", data, uploadSum(data), int64(len(data)))
	if got := putFile(t, ticketURL(t, f, reply), data).StatusCode; got != http.StatusCreated {
		t.Fatal(got)
	}
	restarted, err := newMaterialSpool(f.server.spool.dir, f.server.now)
	if err != nil {
		t.Fatal(err)
	}
	again, err := restarted.offer(f.board, "another-device", "pdf", int64(len(data)), uploadSum(data))
	if err != nil {
		t.Fatal(err)
	}
	if again.kind != "dedup" || string(reply["materialId"]) != strconv.Quote(again.materialID) {
		t.Fatalf("dedup after restart: %+v, first %v", again, reply)
	}
}

func TestSpoolRemovesOrphanParts(t *testing.T) {
	dir := t.TempDir()
	orphan := filepath.Join(dir, "abandoned.part")
	if err := os.WriteFile(orphan, []byte("incomplete"), 0600); err != nil {
		t.Fatal(err)
	}
	boardDir := filepath.Join(dir, "1234567890abcdef")
	if err := os.Mkdir(boardDir, 0700); err != nil {
		t.Fatal(err)
	}
	boardFile := filepath.Join(boardDir, "keep.part")
	if err := os.WriteFile(boardFile, []byte("keep"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := newMaterialSpool(dir, time.Now); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(orphan); !os.IsNotExist(err) {
		t.Fatalf("orphan part still exists or cannot be checked: %v", err)
	}
	if _, err := os.Stat(boardFile); err != nil {
		t.Fatalf("board folder file was removed: %v", err)
	}
}
