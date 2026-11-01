package server

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"time"
)

const (
	spoolFileMaxBytes  int64 = 94371840
	spoolBoardMaxBytes int64 = 300 * 1024 * 1024
	spoolTotalMaxBytes int64 = 1024 * 1024 * 1024
	spoolRetention           = 8 * time.Hour
	spoolEvictMinAge         = 15 * time.Minute
	spoolTicketTTL           = 5 * time.Minute
	spoolSweepInterval       = 5 * time.Minute
)

var (
	errSpoolFull  = errors.New("spool full")
	errTicketGone = errors.New("ticket gone")
	errUploadBusy = errors.New("upload busy")
	errBadUpload  = errors.New("bad upload metadata")
)

var spoolExtensions = map[string]bool{
	"pdf": true, "docx": true, "doc": true, "odt": true, "rtf": true, "txt": true,
	"pptx": true, "ppt": true, "ppsx": true, "odp": true, "xlsx": true, "xls": true,
	"ods": true, "jpg": true, "png": true, "webp": true, "gif": true,
	"mp4": true, "webm": true, "mov": true, "mp3": true, "m4a": true, "wav": true, "ogg": true,
}

type spoolFile struct {
	board      string
	materialID string
	ext        string
	size       int64
	sha256     string
	created    time.Time
}

type uploadTicket struct {
	token      string
	board      string
	device     string
	materialID string
	ext        string
	size       int64
	sha256     string
	expires    time.Time
}

type uploadOffer struct {
	kind       string
	token      string
	materialID string
}

type materialSpool struct {
	mu      sync.Mutex
	dir     string
	now     func() time.Time
	items   map[string]spoolFile
	tickets map[string]uploadTicket
	busy    map[string]uploadTicket
}

func spoolBoardPrefix(board string) string { return board[:16] }

func validUploadMeta(ext string, size int64, hash string) bool {
	if !spoolExtensions[ext] || size < 1 || size > spoolFileMaxBytes || len(hash) != 64 {
		return false
	}
	for _, char := range hash {
		if !(char >= '0' && char <= '9') && !(char >= 'a' && char <= 'f') {
			return false
		}
	}
	return true
}

func newMaterialSpool(dir string, now func() time.Time) (*materialSpool, error) {
	if err := os.MkdirAll(dir, 0700); err != nil {
		return nil, err
	}
	if err := os.Chmod(dir, 0700); err != nil {
		return nil, err
	}
	sp := &materialSpool{
		dir: dir, now: now, items: make(map[string]spoolFile),
		tickets: make(map[string]uploadTicket), busy: make(map[string]uploadTicket),
	}
	boards, err := os.ReadDir(dir)
	if err != nil {
		return nil, err
	}
	for _, board := range boards {
		if board.Type().IsRegular() && strings.HasSuffix(board.Name(), ".part") {
			_ = os.Remove(filepath.Join(dir, board.Name()))
			continue
		}
		if !board.IsDir() || len(board.Name()) != 16 {
			continue
		}
		prefix := board.Name()
		files, err := os.ReadDir(filepath.Join(dir, prefix))
		if err != nil {
			return nil, err
		}
		for _, entry := range files {
			if !entry.Type().IsRegular() {
				continue
			}
			id, ext, ok := strings.Cut(entry.Name(), ".")
			if !ok || !validPairingID(id) || !spoolExtensions[ext] {
				continue
			}
			file := filepath.Join(dir, prefix, entry.Name())
			f, err := os.Open(file)
			if err != nil {
				return nil, err
			}
			info, err := f.Stat()
			if err != nil {
				_ = f.Close()
				return nil, err
			}
			hash := sha256.New()
			_, err = io.Copy(hash, f)
			_ = f.Close()
			if err != nil {
				return nil, err
			}
			sp.items[id] = spoolFile{
				board: prefix, materialID: id, ext: ext, size: info.Size(),
				sha256: hex.EncodeToString(hash.Sum(nil)), created: info.ModTime(),
			}
		}
	}
	sp.sweep()
	return sp, nil
}

func (sp *materialSpool) filePath(item spoolFile) string {
	return filepath.Join(sp.dir, item.board, item.materialID+"."+item.ext)
}

func (sp *materialSpool) removeLocked(item spoolFile) bool {
	err := os.Remove(sp.filePath(item))
	if err != nil && !errors.Is(err, os.ErrNotExist) {
		return false
	}
	delete(sp.items, item.materialID)
	return true
}

func (sp *materialSpool) totalLocked(board string) (int64, int64) {
	var total, owned int64
	add := func(prefix string, size int64) {
		total += size
		if prefix == board {
			owned += size
		}
	}
	for _, item := range sp.items {
		add(item.board, item.size)
	}
	for _, ticket := range sp.tickets {
		add(spoolBoardPrefix(ticket.board), ticket.size)
	}
	for _, ticket := range sp.busy {
		add(spoolBoardPrefix(ticket.board), ticket.size)
	}
	return total, owned
}

func (sp *materialSpool) sweepLocked() {
	now := sp.now()
	for token, ticket := range sp.tickets {
		if !now.Before(ticket.expires) {
			delete(sp.tickets, token)
		}
	}
	items := make([]spoolFile, 0, len(sp.items))
	for _, item := range sp.items {
		if now.Sub(item.created) >= spoolRetention {
			sp.removeLocked(item)
		} else {
			items = append(items, item)
		}
	}
	sort.Slice(items, func(i, j int) bool {
		if items[i].created.Equal(items[j].created) {
			return items[i].materialID < items[j].materialID
		}
		return items[i].created.Before(items[j].created)
	})
	total, _ := sp.totalLocked("")
	for _, item := range items {
		if total <= spoolTotalMaxBytes {
			break
		}
		if sp.removeLocked(item) {
			total -= item.size
		}
	}
}

func (sp *materialSpool) sweep() {
	sp.mu.Lock()
	defer sp.mu.Unlock()
	sp.sweepLocked()
}

func (sp *materialSpool) offer(board, device, ext string, size int64, hash string) (uploadOffer, error) {
	if len(board) < 16 || !validUploadMeta(ext, size, hash) {
		return uploadOffer{}, errBadUpload
	}
	prefix := spoolBoardPrefix(board)
	sp.mu.Lock()
	defer sp.mu.Unlock()
	sp.sweepLocked()
	for _, item := range sp.items {
		if item.board == prefix && item.ext == ext && item.sha256 == hash {
			return uploadOffer{kind: "dedup", materialID: item.materialID}, nil
		}
	}
	total, owned := sp.totalLocked(prefix)
	if owned+size > spoolBoardMaxBytes {
		return uploadOffer{}, errSpoolFull
	}
	if total+size > spoolTotalMaxBytes {
		items := make([]spoolFile, 0, len(sp.items))
		for _, item := range sp.items {
			items = append(items, item)
		}
		sort.Slice(items, func(i, j int) bool { return items[i].created.Before(items[j].created) })
		for _, item := range items {
			if total+size <= spoolTotalMaxBytes {
				break
			}
			if sp.now().Sub(item.created) < spoolEvictMinAge {
				continue
			}
			if sp.removeLocked(item) {
				total -= item.size
			}
		}
		if total+size > spoolTotalMaxBytes {
			return uploadOffer{}, errSpoolFull
		}
	}
	token, err := newPairToken()
	if err != nil {
		return uploadOffer{}, err
	}
	id, err := newPairToken()
	if err != nil {
		return uploadOffer{}, err
	}
	sp.tickets[token] = uploadTicket{
		token: token, board: board, device: device, materialID: id, ext: ext,
		size: size, sha256: hash, expires: sp.now().Add(spoolTicketTTL),
	}
	return uploadOffer{kind: "ticket", token: token, materialID: id}, nil
}

func (sp *materialSpool) consumeTicket(token string) (uploadTicket, error) {
	sp.mu.Lock()
	defer sp.mu.Unlock()
	ticket, exists := sp.tickets[token]
	if !exists || !sp.now().Before(ticket.expires) {
		delete(sp.tickets, token)
		return uploadTicket{}, errTicketGone
	}
	if _, exists := sp.busy[ticket.device]; exists {
		return uploadTicket{}, errUploadBusy
	}
	delete(sp.tickets, token)
	sp.busy[ticket.device] = ticket
	return ticket, nil
}

func (sp *materialSpool) release(ticket uploadTicket) {
	sp.mu.Lock()
	delete(sp.busy, ticket.device)
	sp.mu.Unlock()
}

func (sp *materialSpool) complete(ticket uploadTicket, temp string) error {
	sp.mu.Lock()
	defer sp.mu.Unlock()
	total, owned := sp.totalLocked(spoolBoardPrefix(ticket.board))
	if owned > spoolBoardMaxBytes || total > spoolTotalMaxBytes {
		return errSpoolFull
	}
	dir := filepath.Join(sp.dir, spoolBoardPrefix(ticket.board))
	if err := os.MkdirAll(dir, 0700); err != nil {
		return err
	}
	item := spoolFile{
		board: spoolBoardPrefix(ticket.board), materialID: ticket.materialID, ext: ticket.ext,
		size: ticket.size, sha256: ticket.sha256, created: sp.now(),
	}
	if err := os.Rename(temp, sp.filePath(item)); err != nil {
		return err
	}
	sp.items[item.materialID] = item
	delete(sp.busy, ticket.device)
	return nil
}

func (sp *materialSpool) lookup(board, materialID string) (string, time.Time, bool) {
	if len(board) < 16 || !validPairingID(materialID) {
		return "", time.Time{}, false
	}
	sp.mu.Lock()
	defer sp.mu.Unlock()
	item, ok := sp.items[materialID]
	if !ok || item.board != spoolBoardPrefix(board) || sp.now().Sub(item.created) >= spoolRetention {
		return "", time.Time{}, false
	}
	return sp.filePath(item), item.created, true
}

// RunSpoolSweeper expires temporary lesson files while the server is running.
func (s *Server) RunSpoolSweeper(ctx context.Context) {
	ticker := time.NewTicker(spoolSweepInterval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			s.spool.sweep()
		}
	}
}

func (s *Server) enqueueIncoming(ctx context.Context, board string, ticket uploadTicket) error {
	id, err := newPairToken()
	if err != nil {
		return err
	}
	rev := int64(0)
	args, err := json.Marshal(map[string]any{
		"materialId": ticket.materialID, "ext": ticket.ext, "size": ticket.size, "sha256": ticket.sha256,
	})
	if err != nil {
		return err
	}
	env, err := json.Marshal(map[string]any{
		"v": 1, "kind": "intent", "id": id, "baseRev": rev, "type": "system.incoming", "args": json.RawMessage(args),
	})
	if err != nil {
		return err
	}
	_, err = s.Enqueue(ctx, board, env)
	return err
}
