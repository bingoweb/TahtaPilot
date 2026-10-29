package version

import "testing"

func TestCodename(t *testing.T) {
	for _, tc := range []struct {
		version string
		want    string
	}{
		{"0.001", "Arya"},
		{"0.002", "Melinda"},
		{"0.003", "Taylan"},
		{"0.999", "Taylan"},
		{"1.000", "Taylan"},
		{"1.001", "Arya"},
		{"dev", "Taylan"},
		{"0.0.0-dev", "Taylan"},
		{"1.01", "Taylan"},
	} {
		t.Run(tc.version, func(t *testing.T) {
			if got := Codename(tc.version); got != tc.want {
				t.Fatalf("Codename(%q) = %q, want %q", tc.version, got, tc.want)
			}
		})
	}
}

func TestSignature(t *testing.T) {
	want := [3]string{"Taylan", "Arya", "Melinda"}
	if Signature != want {
		t.Fatalf("Signature = %v, want %v", Signature, want)
	}
}
