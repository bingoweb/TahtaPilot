package board

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/url"
)

var errResponseBody = errors.New("invalid response body")

type statusError struct {
	what error
	code int
	text string
}

func (e *statusError) Error() string { return e.text }
func (e *statusError) Unwrap() error { return e.what }

// failureReason classifies failures without exposing their text or request details.
func failureReason(err error) string {
	if errors.Is(err, context.DeadlineExceeded) {
		return "timeout"
	}
	if timeout, ok := errors.AsType[net.Error](err); ok && timeout.Timeout() {
		return "timeout"
	}
	switch {
	case errors.Is(err, context.Canceled):
		return "canceled"
	case errors.Is(err, ErrServerSignature):
		return "signature"
	case errors.Is(err, ErrClockAdjusted):
		return "clock"
	}
	if _, ok := errors.AsType[*net.DNSError](err); ok {
		return "dns"
	}
	if status, ok := errors.AsType[*statusError](err); ok {
		return fmt.Sprintf("http_%d", status.code)
	}
	if _, ok := errors.AsType[*net.OpError](err); ok {
		return "network"
	}
	if _, ok := errors.AsType[*url.Error](err); ok {
		return "network"
	}
	if errors.Is(err, ErrPollStatus) || errors.Is(err, errResponseBody) {
		return "body"
	}
	return "other"
}
