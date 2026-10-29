package main

import (
	"context"
	"net/http"

	"github.com/taylansoylu/tahtapilot/internal/fieldtests"
)

func measureContentChecks(ctx context.Context, client *http.Client, address string) []fieldtests.Check {
	return fieldtests.MeasureContentChecks(ctx, client, address)
}
