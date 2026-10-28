package server

import (
	"encoding/base64"
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

func TestBoardInviteIssuesSignedSingleUseToken(t *testing.T) {
	s, id, board, clock := authFixture(t)
	s.cfg.PublicURL = "https://tahta.example/"
	w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", nil)
	if w.Code != 200 {
		t.Fatalf("invite = %d %s", w.Code, w.Body.String())
	}
	verifyPollSigned(t, s, id, board, "POST", "/v1/board/invite", *clock, nil, w)
	var got InviteResponse
	dec := json.NewDecoder(strings.NewReader(w.Body.String()))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&got); err != nil {
		t.Fatal(err)
	}
	raw, err := base64.RawURLEncoding.DecodeString(got.Invite)
	if err != nil || len(raw) != 16 || len(got.Invite) != 22 {
		t.Fatalf("token %q", got.Invite)
	}
	if got.URL != "https://tahta.example/e/"+got.Invite || got.ExpiresAt != clock.Add(60*time.Second).Unix() {
		t.Fatalf("response %+v", got)
	}
	var storedID string
	var expires int64
	if err := s.db.QueryRow("SELECT id, expires_at FROM invites WHERE board_id = ?", board).Scan(&storedID, &expires); err != nil {
		t.Fatal(err)
	}
	if storedID != inviteID(got.Invite) || storedID == got.Invite || expires != got.ExpiresAt {
		t.Fatalf("stored %s %d", storedID, expires)
	}

	// A new invite retires the unused one but keeps used ones.
	if _, err := s.db.Exec("INSERT INTO invites (id, board_id, expires_at, used_at) VALUES ('used', ?, 1, 1)", board); err != nil {
		t.Fatal(err)
	}
	*clock = clock.Add(time.Second)
	second := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", nil)
	var next InviteResponse
	if second.Code != 200 || json.Unmarshal(second.Body.Bytes(), &next) != nil || next.Invite == got.Invite {
		t.Fatalf("second invite = %d %s", second.Code, second.Body.String())
	}
	var ids []string
	rows, err := s.db.Query("SELECT id FROM invites WHERE board_id = ? ORDER BY id", board)
	if err != nil {
		t.Fatal(err)
	}
	for rows.Next() {
		var v string
		_ = rows.Scan(&v)
		ids = append(ids, v)
	}
	_ = rows.Close()
	if len(ids) != 2 || !(ids[0] == inviteID(next.Invite) || ids[1] == inviteID(next.Invite)) || !(ids[0] == "used" || ids[1] == "used") {
		t.Fatalf("invites after second = %v", ids)
	}

	// A body is rejected and changes nothing; an unsigned request is 401.
	*clock = clock.Add(time.Second)
	bad := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", []byte("{}"))
	if bad.Code != 400 || !strings.Contains(bad.Body.String(), "bad_request") {
		t.Fatalf("body = %d %s", bad.Code, bad.Body.String())
	}
	var count int
	_ = s.db.QueryRow("SELECT COUNT(*) FROM invites WHERE board_id = ?", board).Scan(&count)
	if count != 2 {
		t.Fatalf("bad request changed invites: %d", count)
	}
	unsigned := httptest.NewRecorder()
	s.Handler().ServeHTTP(unsigned, httptest.NewRequest("POST", "/v1/board/invite", nil))
	if unsigned.Code != 401 {
		t.Fatalf("unsigned = %d", unsigned.Code)
	}
}
