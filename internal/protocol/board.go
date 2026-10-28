package protocol

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"strconv"
	"strings"
)

// HTTP messages between the board daemon and the server (Adım 1.4). They wrap
// envelopes; they are not envelopes themselves.
const (
	HeaderServerSig   = "X-TP-Server-Sig"
	MaxPollEnvelopes  = 64
	MaxEventEnvelopes = 32
	MaxEventsBody     = 64 * 1024
	MaxPollBody       = 1 << 20
	MaxCursor         = 1<<53 - 1
)

type PollResponse struct {
	Cursor    int64             `json:"cursor"`
	Envelopes []json.RawMessage `json:"envelopes"`
}

type EventsRequest struct {
	Envelopes []json.RawMessage `json:"envelopes"`
}

type CursorAhead struct {
	Error  string `json:"error"`
	Cursor int64  `json:"cursor"`
}

// ResponseCanonical is the byte string the server signs for a board response.
// It binds the response to the exact signed request (path, query and time).
func ResponseCanonical(method, requestURI, requestTime string, status int, body []byte) []byte {
	sum := sha256.Sum256(body)
	return []byte("tahtapilot-response-v1\n" + strings.ToUpper(method) + "\n" + requestURI + "\n" +
		requestTime + "\n" + strconv.Itoa(status) + "\n" + hex.EncodeToString(sum[:]))
}
