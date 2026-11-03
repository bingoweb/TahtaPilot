//go:build !race

package e2e

// raceEnabled is true when the test binary is built with -race.
const raceEnabled = false
