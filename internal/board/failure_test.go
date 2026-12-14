package board

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/url"
	"testing"
)

func TestFailureReason(t *testing.T) {
	cases := []struct {
		name string
		err  error
		want string
	}{
		{"deadline", context.DeadlineExceeded, "timeout"},
		{"network timeout", &net.DNSError{IsTimeout: true}, "timeout"},
		{"canceled", context.Canceled, "canceled"},
		{"signature", ErrServerSignature, "signature"},
		{"clock", ErrClockAdjusted, "clock"},
		{"dns", &net.DNSError{Err: "lookup failed"}, "dns"},
		{"http", &statusError{what: ErrPollStatus, code: 503, text: "unexpected server status (HTTP 503)"}, "http_503"},
		{"network operation", &net.OpError{Op: "dial", Net: "tcp", Err: errors.New("unreachable")}, "network"},
		{"url", &url.Error{Op: "Get", URL: "https://example.invalid/?n=example", Err: errors.New("unreachable")}, "network"},
		{"poll body", ErrPollStatus, "body"},
		{"response body", errResponseBody, "body"},
		{"other", errors.New("unexpected failure"), "other"},
		{"private text", errors.New("https://example.invalid/?n=example"), "other"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			for _, err := range []error{tc.err, fmt.Errorf("wrapped: %w", tc.err)} {
				if got := failureReason(err); got != tc.want {
					t.Fatalf("reason = %q, want %q", got, tc.want)
				}
			}
		})
	}
}
