package server

import (
	"bytes"
	"unicode/utf8"
)

// sniffOK checks only the initial 512 bytes of the uploaded file.
func sniffOK(ext string, head []byte) bool {
	prefix := func(p []byte) bool { return bytes.HasPrefix(head, p) }
	switch ext {
	case "pdf":
		return prefix([]byte("%PDF-"))
	case "jpg":
		return prefix([]byte{0xff, 0xd8, 0xff})
	case "png":
		return prefix([]byte{0x89, 'P', 'N', 'G', 0x0d, 0x0a, 0x1a, 0x0a})
	case "webp":
		return len(head) >= 12 && prefix([]byte("RIFF")) && bytes.Equal(head[8:12], []byte("WEBP"))
	case "gif":
		return prefix([]byte("GIF87a")) || prefix([]byte("GIF89a"))
	case "docx", "pptx", "ppsx", "xlsx", "odt", "odp", "ods":
		return prefix([]byte{0x50, 0x4b, 0x03, 0x04})
	case "doc", "ppt", "xls":
		return prefix([]byte{0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1})
	case "rtf":
		return prefix([]byte{'{', '\\', 'r', 't', 'f'})
	case "txt":
		text := head
		if len(text) == 512 {
			// The read may have cut the last character in half.
			for i := 1; i < utf8.UTFMax && i <= len(text); i++ {
				if utf8.RuneStart(text[len(text)-i]) {
					if !utf8.FullRune(text[len(text)-i:]) {
						text = text[:len(text)-i]
					}
					break
				}
			}
		}
		return utf8.Valid(text) && !bytes.ContainsRune(text, 0)
	case "mp4", "m4a":
		return len(head) >= 8 && bytes.Equal(head[4:8], []byte("ftyp"))
	case "webm":
		return prefix([]byte{0x1a, 0x45, 0xdf, 0xa3})
	case "mov":
		return len(head) >= 8 && (bytes.Equal(head[4:8], []byte("ftyp")) || bytes.Equal(head[4:8], []byte("moov")) || bytes.Equal(head[4:8], []byte("mdat")) || bytes.Equal(head[4:8], []byte("wide")) || bytes.Equal(head[4:8], []byte("free")) || bytes.Equal(head[4:8], []byte("skip")))
	case "mp3":
		return prefix([]byte("ID3")) || (len(head) >= 2 && head[0] == 0xff && head[1]&0xe0 == 0xe0)
	case "wav":
		return len(head) >= 12 && prefix([]byte("RIFF")) && bytes.Equal(head[8:12], []byte("WAVE"))
	case "ogg":
		return prefix([]byte("OggS"))
	default:
		return false
	}
}
