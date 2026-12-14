package main

import (
	"archive/zip"
	"bytes"
	"crypto/rand"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"os"
	"path/filepath"
	"strings"
)

const maxFixtureBytes = 94371840

func randomBytes(n int) []byte {
	b := make([]byte, n)
	rand.Read(b)
	return b
}

func generateFixture(ext string) ([]byte, error) {
	switch ext {
	case "pdf":
		return generatePDF(), nil
	case "jpg":
		img := image.NewRGBA(image.Rect(0, 0, 1600, 1200))
		for y := range 1200 {
			for x := range 1600 {
				img.SetRGBA(x, y, color.RGBA{R: uint8(x * 255 / 1599), G: uint8(y * 255 / 1199), B: uint8((x + y) * 255 / 2798), A: 255})
			}
		}
		var b bytes.Buffer
		err := jpeg.Encode(&b, img, &jpeg.Options{Quality: 85})
		return b.Bytes(), err
	default:
		return nil, errors.New("unsupported generated fixture")
	}
}

func generatePDF() []byte {
	content := "BT /F1 24 Tf 72 750 Td (TahtaPilot Kapi 2 olcumu) Tj ET\n"
	objects := []string{
		"<< /Type /Catalog /Pages 2 0 R >>",
		"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
		"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
		"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
		fmt.Sprintf("<< /Length %d >>\nstream\n%sendstream", len(content), content),
	}
	var b bytes.Buffer
	b.WriteString("%PDF-1.4\n")
	offsets := make([]int, len(objects))
	for i, object := range objects {
		offsets[i] = b.Len()
		fmt.Fprintf(&b, "%d 0 obj\n%s\nendobj\n", i+1, object)
	}
	xref := b.Len()
	fmt.Fprintf(&b, "xref\n0 %d\n0000000000 65535 f \n", len(objects)+1)
	for _, offset := range offsets {
		fmt.Fprintf(&b, "%010d 00000 n \n", offset)
	}
	fmt.Fprintf(&b, "trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n", len(objects)+1, xref)
	return b.Bytes()
}

func uniqueZip(source []byte, size int) ([]byte, error) {
	reader, err := zip.NewReader(bytes.NewReader(source), int64(len(source)))
	if err != nil {
		return nil, err
	}
	encode := func(n int) ([]byte, error) {
		var b bytes.Buffer
		writer := zip.NewWriter(&b)
		for _, entry := range reader.File {
			if entry.Name == "tp-unique.bin" {
				return nil, errors.New("fixture already contains unique entry")
			}
			if err := writer.Copy(entry); err != nil {
				return nil, err
			}
		}
		entry, err := writer.CreateHeader(&zip.FileHeader{Name: "tp-unique.bin", Method: zip.Store})
		if err != nil {
			return nil, err
		}
		if _, err := entry.Write(randomBytes(n)); err != nil {
			return nil, err
		}
		if err := writer.Close(); err != nil {
			return nil, err
		}
		return b.Bytes(), nil
	}
	b, err := encode(16)
	if err == nil && len(b) < size {
		b, err = encode(16 + size - len(b))
	}
	return b, err
}

func uniqueBytes(source []byte, ext string, size int) ([]byte, error) {
	if size < 0 || size > maxFixtureBytes || len(source) > maxFixtureBytes {
		return nil, errors.New("invalid fixture size")
	}
	var b bytes.Buffer
	switch ext {
	case "mp4":
		n := max(24, size-len(source))
		b.Write(source)
		binary.Write(&b, binary.BigEndian, uint32(n))
		b.WriteString("free")
		b.Write(randomBytes(n - 8))
	case "jpg":
		if !bytes.HasPrefix(source, []byte{0xff, 0xd8}) {
			return nil, errors.New("invalid JPEG fixture")
		}
		b.Write(source[:2])
		remaining := max(20, size-len(source))
		for remaining > 0 {
			n := min(remaining, 65537)
			if rest := remaining - n; rest > 0 && rest < 5 {
				n -= 5 - rest
			}
			b.Write([]byte{0xff, 0xfe})
			binary.Write(&b, binary.BigEndian, uint16(n-2))
			b.Write(randomBytes(n - 4))
			remaining -= n
		}
		b.Write(source[2:])
	case "pdf":
		at := bytes.LastIndex(source, []byte("startxref"))
		if at <= 0 || (source[at-1] != '\n' && source[at-1] != '\r') {
			return nil, errors.New("invalid PDF fixture")
		}
		b.Write(source[:at])
		remaining := max(34, size-len(source))
		for remaining > 0 {
			n := min(remaining, 1002)
			if rest := remaining - n; rest > 0 && rest < 3 {
				n -= 3 - rest
			}
			b.WriteByte('%')
			payload := hex.EncodeToString(randomBytes((n - 1) / 2))
			b.WriteString(payload[:n-2])
			b.WriteByte('\n')
			remaining -= n
		}
		b.Write(source[at:])
	case "docx", "pptx":
		out, err := uniqueZip(source, size)
		if err != nil {
			return nil, err
		}
		b.Write(out)
	default:
		return nil, errors.New("unsupported unique fixture extension")
	}
	if b.Len() > maxFixtureBytes || b.Len() < size {
		return nil, errors.New("invalid fixture size")
	}
	return b.Bytes(), nil
}

func prepareSend(root string, step scenarioStep) (string, func(), error) {
	if step.Generate != "" && step.File != "" {
		return "", nil, errors.New("file and generate are mutually exclusive")
	}
	if step.Generate == "" && (step.File == "" || !filepath.IsLocal(step.File)) {
		return "", nil, errors.New("invalid file path")
	}
	path := filepath.Join(root, step.File)
	if step.Generate == "" && !step.Unique && step.PadToBytes == 0 {
		return path, func() {}, nil
	}
	ext := step.Generate
	var data []byte
	var err error
	if ext != "" {
		data, err = generateFixture(ext)
	} else {
		ext = strings.TrimPrefix(strings.ToLower(filepath.Ext(path)), ".")
		data, err = os.ReadFile(path)
	}
	if err != nil {
		return "", nil, err
	}
	data, err = uniqueBytes(data, ext, step.PadToBytes)
	if err != nil {
		return "", nil, err
	}
	file, err := os.CreateTemp("", "tp-lab-*."+ext)
	if err != nil {
		return "", nil, err
	}
	name := file.Name()
	cleanup := func() { _ = os.Remove(name) }
	_, err = file.Write(data)
	closeErr := file.Close()
	if err != nil || closeErr != nil {
		cleanup()
		return "", nil, errors.New("temporary fixture write failed")
	}
	return name, cleanup, nil
}
