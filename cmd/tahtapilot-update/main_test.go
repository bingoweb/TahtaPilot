package main

import "testing"

func TestMainRejectsUnknownArgument(t *testing.T) {
	for _, args := range [][]string{{"--unknown"}, {"--system", "--extra"}, {"--system", "--system"}} {
		if system, exitCode := updaterMode(args); system || exitCode != 2 {
			t.Fatalf("args %q: system=%t, exit=%d, want exit 2", args, system, exitCode)
		}
	}
	if system, exitCode := updaterMode(nil); system || exitCode != 0 {
		t.Fatalf("default mode = %t, exit=%d", system, exitCode)
	}
	if system, exitCode := updaterMode([]string{"--system"}); !system || exitCode != 0 {
		t.Fatalf("system mode = %t, exit=%d", system, exitCode)
	}
}
