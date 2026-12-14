package main

import (
	"archive/zip"
	"bytes"
	"encoding/binary"
	"image/jpeg"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestUniqueCopies(t *testing.T) {
	root := projectRoot()
	for _, ext := range []string{"pdf", "jpg", "docx", "pptx", "mp4"} {
		t.Run(ext, func(t *testing.T) {
			var source []byte
			var err error
			switch ext {
			case "pdf", "jpg":
				source, err = generateFixture(ext)
			default:
				name := "ornek." + ext
				if ext == "mp4" {
					name = "ornek-h264.mp4"
				}
				source, err = os.ReadFile(filepath.Join(root, "tools", "etap-spike", "fixtures", "content", name))
			}
			if err != nil {
				t.Fatal(err)
			}
			size := len(source) + 100000
			a, err := uniqueBytes(source, ext, size)
			if err != nil {
				t.Fatal(err)
			}
			b, err := uniqueBytes(source, ext, size)
			if err != nil {
				t.Fatal(err)
			}
			if len(a) < size || len(b) < size || bytes.Equal(a, b) {
				t.Fatalf("unique sizes %d and %d, requested %d", len(a), len(b), size)
			}
			switch ext {
			case "pdf":
				tail := func(data []byte) string {
					i := bytes.LastIndex(data, []byte("startxref"))
					if i < 0 {
						t.Fatal("missing startxref")
					}
					return strings.TrimSpace(string(data[i:]))
				}
				if !bytes.HasSuffix(bytes.TrimSpace(a), []byte("%%EOF")) || tail(a) != tail(source) {
					t.Fatal("PDF trailer or xref offset changed")
				}
			case "jpg":
				img, err := jpeg.Decode(bytes.NewReader(a))
				if err != nil || img.Bounds().Dx() != 1600 || img.Bounds().Dy() != 1200 {
					t.Fatalf("JPEG decode: %v", err)
				}
			case "docx", "pptx":
				z, err := zip.NewReader(bytes.NewReader(a), int64(len(a)))
				if err != nil {
					t.Fatal(err)
				}
				entry := "word/document.xml"
				if ext == "pptx" {
					entry = "ppt/presentation.xml"
				}
				f, err := z.Open(entry)
				if err != nil {
					t.Fatal(err)
				}
				defer f.Close()
				if _, err := io.ReadAll(f); err != nil {
					t.Fatal(err)
				}
				pad, err := z.Open("tp-unique.bin")
				if err != nil {
					t.Fatal(err)
				}
				defer pad.Close()
				if payload, err := io.ReadAll(pad); err != nil || len(payload) < 16 {
					t.Fatalf("unique ZIP entry: %v", err)
				}
			case "mp4":
				if !bytes.HasPrefix(a, source) {
					t.Fatal("MP4 original bytes changed")
				}
				box := a[len(source):]
				if len(box) < 24 || string(box[4:8]) != "free" || int(binary.BigEndian.Uint32(box[:4])) != len(box) {
					t.Fatal("invalid MP4 free box")
				}
			}
		})
	}
}

func TestGeneratedPDF(t *testing.T) {
	pdf, err := generateFixture("pdf")
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) || bytes.Count(pdf, []byte("/Type /Page ")) != 1 ||
		!bytes.Contains(pdf, []byte("TahtaPilot Kapi 2 olcumu")) || !bytes.HasSuffix(bytes.TrimSpace(pdf), []byte("%%EOF")) {
		t.Fatal("generated PDF is missing its single page or trailer")
	}
}
