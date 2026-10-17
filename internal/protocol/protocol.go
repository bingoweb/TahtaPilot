// Package protocol mirrors contracts/schema/envelope.schema.json.
//
// The schema is the source of truth. Every change here must be preceded by a
// change in contracts/ and covered by contracts/fixtures (see fixtures_test.go).
//
// Go components (server, board daemon) validate envelopes structurally. They do
// NOT interpret intent args or BoardState: that authority belongs to the
// reducer in packages/core.
package protocol

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
)

// Version is the protocol version carried in every envelope as "v".
const Version = 1

// MaxEnvelopeBytes is the maximum serialized size of a single envelope.
const MaxEnvelopeBytes = 8 * 1024

// Kind is the envelope discriminator.
type Kind string

const (
	KindIntent  Kind = "intent"
	KindAck     Kind = "ack"
	KindState   Kind = "state"
	KindSync    Kind = "sync"
	KindPointer Kind = "pointer"
)

// ErrorCode values allowed in a negative ack.
type ErrorCode string

const (
	CodeBadRequest   ErrorCode = "bad_request"
	CodeUnknownType  ErrorCode = "unknown_type"
	CodeBadArgs      ErrorCode = "bad_args"
	CodeForbidden    ErrorCode = "forbidden"
	CodeInvalidState ErrorCode = "invalid_state"
	CodeLeaseInvalid ErrorCode = "lease_invalid"
	CodeShellOffline ErrorCode = "shell_offline"
	CodeRateLimited  ErrorCode = "rate_limited"
	CodeInternal     ErrorCode = "internal"
)

var validCodes = map[ErrorCode]bool{
	CodeBadRequest: true, CodeUnknownType: true, CodeBadArgs: true, CodeForbidden: true,
	CodeInvalidState: true, CodeLeaseInvalid: true, CodeShellOffline: true,
	CodeRateLimited: true, CodeInternal: true,
}

// PatchOp is one RFC 6902 subset operation.
type PatchOp struct {
	Op    string          `json:"op"`
	Path  string          `json:"path"`
	Value json.RawMessage `json:"value,omitempty"`
}

// Envelope is the union of all envelope kinds. Only the fields relevant to
// Kind are populated; Decode enforces which ones.
type Envelope struct {
	V    int  `json:"v"`
	Kind Kind `json:"kind"`

	// intent + ack
	ID string `json:"id,omitempty"`

	// intent
	Lease   string          `json:"lease,omitempty"`
	BaseRev *int64          `json:"baseRev,omitempty"`
	Type    string          `json:"type,omitempty"`
	Args    json.RawMessage `json:"args,omitempty"`

	// ack
	OK      *bool     `json:"ok,omitempty"`
	Code    ErrorCode `json:"code,omitempty"`
	Message string    `json:"message,omitempty"`

	// ack + state
	Rev *int64 `json:"rev,omitempty"`

	// state (opaque to Go: the board daemon and server only forward it)
	Snapshot json.RawMessage `json:"snapshot,omitempty"`
	Patch    []PatchOp       `json:"patch,omitempty"`

	// pointer
	X *float64 `json:"x,omitempty"`
	Y *float64 `json:"y,omitempty"`
}

var (
	idPattern   = regexp.MustCompile(`^[A-Za-z0-9_-]{16,64}$`)
	typePattern = regexp.MustCompile(`^[a-z]+(\.[a-z]+)+$`)
	pathPattern = regexp.MustCompile(`^(/[^/]+)+$`)
)

// ErrInvalid wraps every validation failure.
var ErrInvalid = errors.New("invalid envelope")

func invalid(format string, a ...any) error {
	return fmt.Errorf("%w: %s", ErrInvalid, fmt.Sprintf(format, a...))
}

// allowedFields lists the JSON keys each kind may carry (additionalProperties: false).
var allowedFields = map[Kind]map[string]bool{
	KindIntent:  set("v", "kind", "id", "lease", "baseRev", "type", "args"),
	KindAck:     set("v", "kind", "id", "ok", "rev", "code", "message"),
	KindState:   set("v", "kind", "rev", "snapshot", "patch"),
	KindSync:    set("v", "kind"),
	KindPointer: set("v", "kind", "x", "y"),
}

func set(keys ...string) map[string]bool {
	m := make(map[string]bool, len(keys))
	for _, k := range keys {
		m[k] = true
	}
	return m
}

// Decode parses and structurally validates one envelope.
func Decode(data []byte) (*Envelope, error) {
	if len(data) > MaxEnvelopeBytes {
		return nil, invalid("envelope exceeds %d bytes", MaxEnvelopeBytes)
	}

	var raw map[string]json.RawMessage
	if err := json.Unmarshal(data, &raw); err != nil {
		return nil, invalid("not a JSON object: %v", err)
	}

	var env Envelope
	dec := json.NewDecoder(bytes.NewReader(data))
	if err := dec.Decode(&env); err != nil {
		return nil, invalid("decode: %v", err)
	}

	if env.V != Version {
		return nil, invalid("unsupported version %d", env.V)
	}
	allowed, ok := allowedFields[env.Kind]
	if !ok {
		return nil, invalid("unknown kind %q", env.Kind)
	}
	for k := range raw {
		if !allowed[k] {
			return nil, invalid("field %q not allowed for kind %q", k, env.Kind)
		}
	}

	switch env.Kind {
	case KindIntent:
		return &env, validateIntent(&env, raw)
	case KindAck:
		return &env, validateAck(&env)
	case KindState:
		return &env, validateState(&env, raw)
	case KindSync:
		return &env, nil
	case KindPointer:
		return &env, validatePointer(&env)
	}
	return nil, invalid("unreachable kind %q", env.Kind)
}

func validateIntent(env *Envelope, raw map[string]json.RawMessage) error {
	if !idPattern.MatchString(env.ID) {
		return invalid("intent id must match %s", idPattern)
	}
	if env.BaseRev == nil || *env.BaseRev < 0 {
		return invalid("intent baseRev must be a non-negative integer")
	}
	if len(env.Type) < 3 || len(env.Type) > 64 || !typePattern.MatchString(env.Type) {
		return invalid("intent type %q is malformed", env.Type)
	}
	if env.Lease != "" && (len(env.Lease) < 8 || len(env.Lease) > 128) {
		return invalid("intent lease length out of range")
	}
	args, ok := raw["args"]
	if !ok {
		return invalid("intent args required")
	}
	trimmed := bytes.TrimSpace(args)
	if len(trimmed) == 0 || trimmed[0] != '{' {
		return invalid("intent args must be an object")
	}
	return nil
}

func validateAck(env *Envelope) error {
	if !idPattern.MatchString(env.ID) {
		return invalid("ack id must match %s", idPattern)
	}
	if env.OK == nil {
		return invalid("ack ok required")
	}
	if len(env.Message) > 200 {
		return invalid("ack message too long")
	}
	if *env.OK {
		if env.Rev == nil || *env.Rev < 0 {
			return invalid("positive ack requires rev")
		}
		if env.Code != "" {
			return invalid("positive ack must not carry code")
		}
		return nil
	}
	if !validCodes[env.Code] {
		return invalid("negative ack requires a known code, got %q", env.Code)
	}
	return nil
}

func validateState(env *Envelope, raw map[string]json.RawMessage) error {
	if env.Rev == nil || *env.Rev < 0 {
		return invalid("state rev required")
	}
	_, hasSnap := raw["snapshot"]
	_, hasPatch := raw["patch"]
	if hasSnap == hasPatch {
		return invalid("state must carry exactly one of snapshot or patch")
	}
	if hasSnap {
		s := bytes.TrimSpace(env.Snapshot)
		if len(s) == 0 || s[0] != '{' {
			return invalid("state snapshot must be an object")
		}
	}
	for i, op := range env.Patch {
		switch op.Op {
		case "add", "replace", "remove":
		default:
			return invalid("patch[%d] op %q not allowed", i, op.Op)
		}
		if !pathPattern.MatchString(op.Path) {
			return invalid("patch[%d] path %q malformed", i, op.Path)
		}
	}
	return nil
}

func validatePointer(env *Envelope) error {
	if env.X == nil || env.Y == nil {
		return invalid("pointer requires x and y")
	}
	if *env.X < 0 || *env.X > 1 || *env.Y < 0 || *env.Y > 1 {
		return invalid("pointer coordinates must be within [0,1]")
	}
	return nil
}

// NewAckError builds a negative ack for an intent id.
func NewAckError(id string, code ErrorCode, message string) Envelope {
	f := false
	return Envelope{V: Version, Kind: KindAck, ID: id, OK: &f, Code: code, Message: message}
}
