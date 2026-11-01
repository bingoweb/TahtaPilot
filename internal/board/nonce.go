package board

import (
	"crypto/rand"
	"encoding/base64"
	"strings"
)

// withNonce appends a random n=<16 chars> query parameter so that no two
// signed board requests share a canonical string (P-26).
func withNonce(requestURI string) string {
	var b [12]byte
	if _, err := rand.Read(b[:]); err != nil {
		panic("crypto/rand: " + err.Error())
	}
	sep := "?"
	if strings.Contains(requestURI, "?") {
		sep = "&"
	}
	return requestURI + sep + "n=" + base64.RawURLEncoding.EncodeToString(b[:])
}
