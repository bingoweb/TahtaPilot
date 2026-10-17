package fieldtests

import (
	"context"
	"os"
	"os/exec"
	"runtime"
	"strings"
	"time"
)

type System struct {
	At       string `json:"at"`
	OS       string `json:"os"`
	Arch     string `json:"arch"`
	Session  string `json:"session"`
	Desktop  string `json:"desktop"`
	Vendor   string `json:"vendor"`
	Model    string `json:"model"`
	Release  string `json:"release"`
	WebKit   string `json:"webkit"`
	Cinnamon string `json:"cinnamon"`
	Displays string `json:"displays"`
	State    string `json:"state"`
}

func CollectSystem(ctx context.Context) System {
	read := func(path string) string {
		raw, _ := os.ReadFile(path)
		if len(raw) > 8000 {
			raw = raw[:8000]
		}
		return strings.TrimSpace(string(raw))
	}
	command := func(name string, args ...string) string {
		ctx, stop := context.WithTimeout(ctx, 3*time.Second)
		defer stop()
		out, err := exec.CommandContext(ctx, name, args...).Output()
		if err != nil {
			return "unavailable"
		}
		if len(out) > 8000 {
			out = out[:8000]
		}
		return strings.TrimSpace(string(out))
	}
	out := System{At: time.Now().UTC().Format(time.RFC3339), OS: runtime.GOOS, Arch: runtime.GOARCH, Session: os.Getenv("XDG_SESSION_TYPE"), Desktop: os.Getenv("XDG_CURRENT_DESKTOP"), Vendor: read("/sys/class/dmi/id/sys_vendor"), Model: read("/sys/class/dmi/id/product_name"), Release: read("/etc/os-release"), State: "warning"}
	if runtime.GOOS == "linux" {
		out.WebKit = command("dpkg-query", "-W", "-f=${Package} ${Version}\n", "libwebkit2gtk-4.1-0")
		out.Cinnamon = command("cinnamon", "--version")
		out.Displays = command("xrandr", "--current")
		if out.Session == "x11" && out.WebKit != "unavailable" && out.Cinnamon != "unavailable" {
			out.State = "passed"
		}
	}
	return out
}
