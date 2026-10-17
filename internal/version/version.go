// Package version carries build metadata, set with -ldflags at release time:
//
//	-X github.com/taylansoylu/tahtapilot/internal/version.Version=0.2.0
package version

// Version is the product version. "dev" for local builds.
var Version = "dev"
