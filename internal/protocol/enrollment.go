package protocol

import (
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"unicode/utf8"
)

const MaxEnrollmentBytes = 4096

// EnrollmentRequest mirrors contracts/schema/enrollment.schema.json#/$defs/request.
type EnrollmentRequest struct {
	ActivationCode string `json:"activationCode"`
	PublicKey      string `json:"publicKey"`
	Name           string `json:"name"`
}

// EnrollmentResponse is returned only after the board key has been persisted.
type EnrollmentResponse struct {
	BoardID         string `json:"boardId"`
	ServerPublicKey string `json:"serverPublicKey"`
}

func DecodeEnrollmentRequest(data []byte) (EnrollmentRequest, error) {
	f, err := enrollmentFields(data, "activationCode", "publicKey", "name")
	if err != nil {
		return EnrollmentRequest{}, err
	}
	if utf8.RuneCountInString(f["activationCode"]) > 256 || utf8.RuneCountInString(f["name"]) > 128 || !enrollmentKey(f["publicKey"]) {
		return EnrollmentRequest{}, fmt.Errorf("%w: invalid enrollment request", ErrInvalid)
	}
	return EnrollmentRequest{f["activationCode"], f["publicKey"], f["name"]}, nil
}

func DecodeEnrollmentResponse(data []byte) (EnrollmentResponse, error) {
	f, err := enrollmentFields(data, "boardId", "serverPublicKey")
	if err != nil {
		return EnrollmentResponse{}, err
	}
	id, err := hex.DecodeString(f["boardId"])
	if err != nil || len(id) != 32 || hex.EncodeToString(id) != f["boardId"] || !enrollmentKey(f["serverPublicKey"]) {
		return EnrollmentResponse{}, fmt.Errorf("%w: invalid enrollment response", ErrInvalid)
	}
	return EnrollmentResponse{f["boardId"], f["serverPublicKey"]}, nil
}

func enrollmentKey(value string) bool {
	key, err := base64.RawURLEncoding.Strict().DecodeString(value)
	return err == nil && len(key) == 32 && base64.RawURLEncoding.EncodeToString(key) == value
}

func enrollmentFields(data []byte, keys ...string) (map[string]string, error) {
	if len(data) > MaxEnrollmentBytes {
		return nil, fmt.Errorf("%w: enrollment too large", ErrInvalid)
	}
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(data, &fields); err != nil {
		return nil, fmt.Errorf("%w: invalid enrollment JSON", ErrInvalid)
	}
	if len(fields) != len(keys) {
		return nil, fmt.Errorf("%w: enrollment fields", ErrInvalid)
	}
	values := make(map[string]string, len(keys))
	for _, key := range keys {
		var value string
		if err := json.Unmarshal(fields[key], &value); err != nil || value == "" {
			return nil, fmt.Errorf("%w: enrollment field %s", ErrInvalid, key)
		}
		values[key] = value
	}
	return values, nil
}
