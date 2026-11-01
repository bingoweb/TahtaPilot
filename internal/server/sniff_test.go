package server

import (
	"strings"
	"testing"
)

func TestSniffAcceptsEverySignature(t *testing.T) {
	zip := []byte{0x50, 0x4b, 0x03, 0x04, 0x14, 0x00}
	ole := []byte{0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1}
	samples := map[string][]byte{
		"pdf": []byte("%PDF-1.7\n"), "rtf": []byte("{\\rtf1\\ansi"),
		"txt": []byte("Lesson notes"), "jpg": {0xff, 0xd8, 0xff, 0xe0},
		"png":  {0x89, 'P', 'N', 'G', 0x0d, 0x0a, 0x1a, 0x0a},
		"webp": []byte("RIFF\x01\x00\x00\x00WEBP"), "gif": []byte("GIF89a"),
		"mp4": []byte("\x00\x00\x00\x18ftypisom"), "webm": {0x1a, 0x45, 0xdf, 0xa3},
		"mp3": []byte("ID3\x04\x00"), "m4a": []byte("\x00\x00\x00\x18ftypM4A "),
		"wav": []byte("RIFF\x12\x00\x00\x00WAVE"), "ogg": []byte("OggS\x00"),
	}
	for _, ext := range []string{"docx", "pptx", "ppsx", "xlsx", "odt", "odp", "ods"} {
		samples[ext] = zip
	}
	for _, ext := range []string{"doc", "ppt", "xls"} {
		samples[ext] = ole
	}
	samples["gif"] = []byte("GIF87a")
	samples["mp3"] = []byte{0xff, 0xfb, 0x90, 0x44}
	for ext, head := range samples {
		t.Run(ext, func(t *testing.T) {
			if !sniffOK(ext, head) {
				t.Fatalf("rejected a valid %s signature", ext)
			}
		})
	}
	if !sniffOK("gif", []byte("GIF89a")) || !sniffOK("mp3", []byte("ID3\x03")) {
		t.Fatal("alternate signatures not accepted")
	}
}

func TestSniffMOVHeaders(t *testing.T) {
	for _, tc := range []struct {
		name string
		head []byte
		want bool
	}{
		{"quicktime ftyp", []byte("\x00\x00\x00\x14ftypqt  "), true},
		{"moov atom", []byte("\x00\x00\x00\x10moov\x00\x00\x00\x00"), true},
		{"pdf masquerading as mov", []byte("%PDF-1.7\n"), false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if got := sniffOK("mov", tc.head); got != tc.want {
				t.Fatalf("sniffOK(mov, %q) = %t, want %t", tc.name, got, tc.want)
			}
		})
	}
}

func TestSniffTxtCutCharacter(t *testing.T) {
	cases := []struct {
		name string
		head []byte
		want bool
	}{
		{"two-byte cut", []byte(strings.Repeat("a", 511) + "şçğ")[:512], true},
		{"three-byte cut", []byte(strings.Repeat("a", 510) + "€x")[:512], true},
		{"invalid final byte", append([]byte(strings.Repeat("a", 511)), 0xff), false},
		{"NUL before cut character", []byte(strings.Repeat("a", 510) + "\x00ş")[:512], false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if got := sniffOK("txt", tc.head); got != tc.want {
				t.Fatalf("sniffOK(txt, %q) = %t, want %t", tc.name, got, tc.want)
			}
		})
	}
}

func TestSniffRejectsMismatch(t *testing.T) {
	for _, tc := range []struct {
		ext  string
		head []byte
	}{
		{"pdf", []byte{0x89, 'P', 'N', 'G', 0x0d, 0x0a, 0x1a, 0x0a}},
		{"txt", append([]byte("hello"), 0, '!')},
		{"txt", []byte{0xff, 0xfe}},
		{"docx", []byte("%PDF-1.7")},
		{"exe", []byte("MZ")},
		{"webp", []byte("RIFF\x00\x00\x00\x00WAVX")},
	} {
		t.Run(tc.ext, func(t *testing.T) {
			if sniffOK(tc.ext, tc.head) {
				t.Fatalf("accepted %s with a mismatched signature", tc.ext)
			}
		})
	}
}
