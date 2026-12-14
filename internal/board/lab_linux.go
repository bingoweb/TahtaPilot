//go:build linux

package board

import (
	"context"
	"encoding/binary"
	"errors"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"time"
)

func runJournal(ctx context.Context, lines int) ([]byte, error) {
	tctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	out, err := exec.CommandContext(tctx, "journalctl",
		"--unit=tahtapilotd.service", "--unit=tahtapilot-update.service", "--unit=tahtapilot-system-update.service",
		"--boot", "--no-pager", "--output=short-iso", "--lines="+strconv.Itoa(lines)).Output()
	if errors.Is(tctx.Err(), context.DeadlineExceeded) {
		return nil, context.DeadlineExceeded
	}
	return out, err
}

// diskFreeMB reports the space an unprivileged user can still write under path, in MiB.
func diskFreeMB(path string) (int64, bool) {
	var st syscall.Statfs_t
	if err := syscall.Statfs(path, &st); err != nil {
		return 0, false
	}
	return int64(st.Bavail) * int64(st.Bsize) / (1 << 20), true
}

// health uses the already admitted desktop peer, not the daemon service UID.
func (s *labService) health() map[string]int64 {
	uid := -1
	vault := ""
	if s.ipc != nil {
		s.ipc.mu.Lock()
		if s.ipc.conn != nil && s.ipc.greeted {
			uid = peerUID(s.ipc.conn)
		}
		s.ipc.mu.Unlock()
		if s.ipc.StateDir != "" {
			vault = filepath.Join(s.ipc.StateDir, "vault")
		}
	}
	return boardHealth("/proc", vault, uid)
}

func procStatusValue(status, key string, index int) (int64, bool) {
	for line := range strings.SplitSeq(status, "\n") {
		if value, ok := strings.CutPrefix(line, key+":"); ok {
			fields := strings.Fields(value)
			if len(fields) > index {
				n, err := strconv.ParseInt(fields[index], 10, 64)
				return n, err == nil && n >= 0
			}
		}
	}
	return 0, false
}

// Linux exposes the actual USER_HZ as AT_CLKTCK in the process auxiliary vector.
func procClockTicks(root string) (uint64, bool) {
	raw, err := os.ReadFile(filepath.Join(root, "self", "auxv"))
	if err != nil {
		return 0, false
	}
	word := strconv.IntSize / 8
	readWord := func(b []byte) uint64 {
		if word == 8 {
			return binary.NativeEndian.Uint64(b)
		}
		return uint64(binary.NativeEndian.Uint32(b))
	}
	for len(raw) >= 2*word {
		tag := readWord(raw[:word])
		if tag == 0 {
			break
		}
		if tag == 17 { // AT_CLKTCK
			value := readWord(raw[word : 2*word])
			return value, value > 0
		}
		raw = raw[2*word:]
	}
	return 0, false
}

func procUptime(root string) (float64, bool) {
	raw, err := os.ReadFile(filepath.Join(root, "uptime"))
	if err != nil {
		return 0, false
	}
	fields := strings.Fields(string(raw))
	if len(fields) == 0 {
		return 0, false
	}
	seconds, err := strconv.ParseFloat(fields[0], 64)
	return seconds, err == nil && seconds >= 0 && !math.IsInf(seconds, 0)
}

func procStartTicks(dir string) (uint64, bool) {
	raw, err := os.ReadFile(filepath.Join(dir, "stat"))
	if err != nil {
		return 0, false
	}
	// The parenthesized comm can itself contain spaces or closing parentheses.
	end := strings.LastIndexByte(string(raw), ')')
	if end < 0 {
		return 0, false
	}
	fields := strings.Fields(string(raw[end+1:]))
	if len(fields) <= 19 {
		return 0, false
	}
	ticks, err := strconv.ParseUint(fields[19], 10, 64) // field 22
	return ticks, err == nil
}

func collectShellHealth(root string, uid int, health map[string]int64) {
	if uid < 0 {
		return
	}
	entries, err := os.ReadDir(root)
	if err != nil {
		return
	}
	var rss int64
	var oldest uint64
	hasShell := false
	rssOK, startOK := true, true
	for _, entry := range entries {
		pid, err := strconv.Atoi(entry.Name())
		if err != nil || pid <= 0 || !entry.IsDir() {
			continue
		}
		dir := filepath.Join(root, entry.Name())
		raw, err := os.ReadFile(filepath.Join(dir, "comm"))
		if err != nil {
			continue
		}
		comm := strings.TrimSuffix(string(raw), "\n")
		switch comm {
		case "tahtapilot-sahn", "WebKitWebProces", "WebKitNetworkP":
		default:
			continue
		}
		status, err := os.ReadFile(filepath.Join(dir, "status"))
		owner, ownerOK := procStatusValue(string(status), "Uid", 1)
		if err != nil || !ownerOK {
			rssOK = false
			if comm == "tahtapilot-sahn" {
				startOK = false
			}
			continue
		}
		if owner != int64(uid) {
			continue
		}
		if value, ok := procStatusValue(string(status), "VmRSS", 0); ok {
			rss += value
		} else {
			rssOK = false
		}
		if comm == "tahtapilot-sahn" {
			ticks, ok := procStartTicks(dir)
			if !ok {
				startOK = false
				continue
			}
			if !hasShell || ticks < oldest {
				oldest = ticks
			}
			hasShell = true
		}
	}
	if rssOK {
		health["shellRssMB"] = rss / 1024
	}
	if hasShell && startOK {
		ticks, ticksOK := procClockTicks(root)
		uptime, uptimeOK := procUptime(root)
		if ticksOK && uptimeOK {
			age := uptime - float64(oldest)/float64(ticks)
			if age >= 0 && age < float64(math.MaxInt64) {
				health["shellUptimeS"] = int64(age)
			}
		}
	}
}

func boardHealth(root, vault string, shellUID int) map[string]int64 {
	health := make(map[string]int64)
	if status, err := os.ReadFile(filepath.Join(root, "self", "status")); err == nil {
		if value, ok := procStatusValue(string(status), "VmRSS", 0); ok {
			health["daemonRssMB"] = value / 1024
		}
	}
	collectShellHealth(root, shellUID, health)
	if vault != "" {
		if files, err := os.ReadDir(vault); err == nil {
			var count, total int64
			sizeOK := true
			for _, file := range files {
				if !file.Type().IsRegular() || strings.HasSuffix(file.Name(), ".part") {
					continue
				}
				count++
				info, err := file.Info()
				if err != nil {
					sizeOK = false
					continue
				}
				total += info.Size()
			}
			health["vaultFiles"] = count
			if sizeOK {
				health["vaultMB"] = total / (1 << 20)
			}
		}
	}
	if entries, err := os.ReadDir(filepath.Join(root, "self", "fd")); err == nil {
		health["openFds"] = int64(len(entries))
	}
	return health
}
