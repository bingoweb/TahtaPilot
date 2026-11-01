package board

import (
	"regexp"
	"strings"
	"testing"
)

func TestWithNonceQuerySeparator(t *testing.T) {
	for _, tc := range []struct{ path, prefix string }{{"/a", "/a?n="}, {"/a?x=1", "/a?x=1&n="}} {
		got := withNonce(tc.path)
		if !strings.HasPrefix(got, tc.prefix) || !regexp.MustCompile(`^[A-Za-z0-9_-]{16}$`).MatchString(strings.TrimPrefix(got, tc.prefix)) {
			t.Fatalf("withNonce(%q) = %q", tc.path, got)
		}
	}
}

func TestWithNonceUnique(t *testing.T) {
	seen := make(map[string]bool)
	for i := 0; i < 1000; i++ {
		got := withNonce("/a")
		if seen[got] {
			t.Fatalf("duplicate: %s", got)
		}
		seen[got] = true
	}
}
