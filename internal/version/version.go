// Package version carries build metadata, set with -ldflags at release time:
//
//	-X github.com/taylansoylu/tahtapilot/internal/version.Version=0.2.0
package version

import (
	"strconv"
	"strings"
)

// Version is the product version. "dev" for local builds.
var Version = "dev"

// Signature is carried by every build. It is never shown in the board or phone interface.
var Signature = [3]string{"Taylan", "Arya", "Melinda"}

// Codename names a release: for an A.BBB version it is Signature[BBB % 3]
// (0.001 Arya, 0.002 Melinda, 0.003 Taylan, 1.000 Taylan); any other version is "Taylan".
func Codename(v string) string {
	dot := strings.IndexByte(v, '.')
	if dot < 1 || len(v)-dot-1 != 3 {
		return Signature[0]
	}
	n, err := strconv.Atoi(v[dot+1:])
	if err != nil || n < 0 {
		return Signature[0]
	}
	if _, err := strconv.Atoi(v[:dot]); err != nil {
		return Signature[0]
	}
	return Signature[n%3]
}
