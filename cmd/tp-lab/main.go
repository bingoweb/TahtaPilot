// Command-line access to the token-protected board laboratory.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"maps"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
)

const defaultLabURL = "https://tahtapilot.taylansoylu.tech"
const maxFullJPEG = 4 << 20
const maxLiveJPEG = 200 << 10

type runtimeConfig struct {
	URL   string
	Token string
	Home  string
	Root  string
	HTTP  *http.Client
	Now   func() time.Time
}

type labClient struct {
	base  string
	token string
	http  *http.Client
	now   func() time.Time
	root  string
}

type boardItem struct {
	Board      string `json:"board"`
	Short      string `json:"short"`
	Name       string `json:"name"`
	Version    string `json:"version"`
	Polls      int    `json:"polls"`
	LastSeenAt int64  `json:"lastSeenAt"`
	Online     bool   `json:"online"`
	Controlled bool   `json:"controlled"`
}

type commandResult struct {
	ID     string          `json:"id"`
	Board  string          `json:"board"`
	Kind   string          `json:"kind"`
	Status string          `json:"status"`
	OK     *bool           `json:"ok"`
	Error  string          `json:"error"`
	Data   json.RawMessage `json:"data"`
	Shot   string          `json:"shot"`
}

func main() {
	home, _ := os.UserHomeDir()
	code, err := execute(context.Background(), os.Args[1:], os.Stdout, runtimeConfig{
		URL: os.Getenv("TP_LAB_URL"), Token: os.Getenv("TP_LAB_TOKEN"), Home: home,
	})
	if err != nil {
		// Request URLs never include credentials; API failures print only their code.
		fmt.Fprintln(os.Stderr, err)
	}
	os.Exit(code)
}

func readToken(env, home string) (string, error) {
	if token := strings.TrimSpace(env); token != "" {
		return token, nil
	}
	if home == "" {
		var err error
		home, err = os.UserHomeDir()
		if err != nil {
			return "", errors.New("lab token not found")
		}
	}
	data, err := os.ReadFile(filepath.Join(home, ".tahtapilot", "lab-token.txt"))
	if err != nil || len(bytes.TrimSpace(data)) == 0 {
		return "", errors.New("lab token not found")
	}
	return strings.TrimSpace(string(data)), nil
}

func projectRoot() string {
	cwd, err := os.Getwd()
	if err != nil {
		return "."
	}
	for p := cwd; ; p = filepath.Dir(p) {
		if _, err := os.Stat(filepath.Join(p, "go.mod")); err == nil {
			return p
		}
		if filepath.Dir(p) == p {
			return cwd
		}
	}
}

func newLabClient(cfg runtimeConfig) (*labClient, error) {
	token, err := readToken(cfg.Token, cfg.Home)
	if err != nil {
		return nil, err
	}
	base := strings.TrimSuffix(strings.TrimSpace(cfg.URL), "/")
	if base == "" {
		base = defaultLabURL
	}
	parsed, err := url.Parse(base)
	if err != nil || (parsed.Scheme != "http" && parsed.Scheme != "https") || parsed.Host == "" ||
		parsed.User != nil || parsed.RawQuery != "" || parsed.Fragment != "" {
		return nil, errors.New("invalid lab URL")
	}
	httpClient := cfg.HTTP
	if httpClient == nil {
		httpClient = &http.Client{
			Timeout: 120 * time.Second,
			CheckRedirect: func(*http.Request, []*http.Request) error {
				return http.ErrUseLastResponse
			},
		}
	}
	now := cfg.Now
	if now == nil {
		now = time.Now
	}
	root := cfg.Root
	if root == "" {
		root = projectRoot()
	}
	return &labClient{base: base, token: token, http: httpClient, now: now, root: root}, nil
}

func (c *labClient) request(ctx context.Context, method, route string, body io.Reader, maxResponse int64) (int, []byte, http.Header, error) {
	req, err := http.NewRequestWithContext(ctx, method, c.base+route, body)
	if err != nil {
		return 0, nil, nil, errors.New("lab request failed")
	}
	req.Header.Set("Authorization", "Bearer "+c.token)
	if method == http.MethodPost && body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := c.http.Do(req)
	if err != nil {
		return 0, nil, nil, errors.New("lab request failed")
	}
	defer resp.Body.Close()
	data, err := io.ReadAll(io.LimitReader(resp.Body, maxResponse+1))
	if err != nil || int64(len(data)) > maxResponse {
		return 0, nil, nil, errors.New("lab response too large")
	}
	return resp.StatusCode, data, resp.Header, nil
}

func errorCode(code int, raw []byte) error {
	var result struct {
		Error string `json:"error"`
	}
	if json.Unmarshal(raw, &result) == nil && result.Error != "" {
		return errors.New(result.Error)
	}
	return fmt.Errorf("lab HTTP %d", code)
}

func (c *labClient) jsonRequest(ctx context.Context, method, route string, payload any, out any) ([]byte, error) {
	var data io.Reader
	if payload != nil {
		raw, err := json.Marshal(payload)
		if err != nil {
			return nil, errors.New("invalid lab request")
		}
		data = bytes.NewReader(raw)
	}
	code, raw, _, err := c.request(ctx, method, route, data, 2<<20)
	if err != nil {
		return nil, err
	}
	if code < 200 || code >= 300 {
		return nil, errorCode(code, raw)
	}
	if out != nil && json.Unmarshal(raw, out) != nil {
		return nil, errors.New("invalid lab response")
	}
	return raw, nil
}

func (c *labClient) listBoards(ctx context.Context) ([]boardItem, []byte, error) {
	var boards []boardItem
	raw, err := c.jsonRequest(ctx, http.MethodGet, "/v1/lab/boards", nil, &boards)
	return boards, raw, err
}

func (c *labClient) selectBoard(ctx context.Context, requested string) (boardItem, error) {
	boards, _, err := c.listBoards(ctx)
	if err != nil {
		return boardItem{}, err
	}
	if requested != "" {
		if len(requested) != 8 && len(requested) != 64 {
			return boardItem{}, errors.New("invalid board id")
		}
		var matched *boardItem
		for i := range boards {
			b := &boards[i]
			if b.Board == requested || (len(requested) == 8 && strings.HasPrefix(b.Board, requested)) {
				if matched != nil {
					return boardItem{}, errors.New("ambiguous board")
				}
				matched = b
			}
		}
		if matched == nil {
			return boardItem{}, errors.New("board not found")
		}
		return *matched, nil
	}
	online := make([]boardItem, 0, len(boards))
	for _, b := range boards {
		if b.Online {
			online = append(online, b)
		}
	}
	if len(online) == 0 {
		return boardItem{}, errors.New("no board online")
	}
	sort.Slice(online, func(i, j int) bool { return online[i].LastSeenAt > online[j].LastSeenAt })
	return online[0], nil
}

func validLabID(id string) bool {
	if len(id) != 22 {
		return false
	}
	for _, ch := range []byte(id) {
		if (ch < 'A' || ch > 'Z') && (ch < 'a' || ch > 'z') &&
			(ch < '0' || ch > '9') && ch != '_' && ch != '-' {
			return false
		}
	}
	return true
}

func (c *labClient) beginCommand(ctx context.Context, board, kind string, args any) (string, error) {
	if args == nil {
		args = map[string]any{}
	}
	var response struct {
		ID string `json:"id"`
	}
	_, err := c.jsonRequest(ctx, http.MethodPost,
		"/v1/lab/boards/"+board+"/commands",
		map[string]any{"kind": kind, "args": args}, &response)
	if err != nil {
		return "", err
	}
	if !validLabID(response.ID) {
		return "", errors.New("invalid lab command id")
	}
	return response.ID, nil
}

func (c *labClient) awaitCommand(ctx context.Context, id string) (commandResult, []byte, error) {
	return c.awaitCommandWithin(ctx, id, 90*time.Second)
}

// awaitCommandWithin waits up to limit for the board's answer.
func (c *labClient) awaitCommandWithin(ctx context.Context, id string, limit time.Duration) (commandResult, []byte, error) {
	ctx, cancel := context.WithTimeout(ctx, limit)
	defer cancel()
	for {
		var result commandResult
		raw, err := c.jsonRequest(ctx, http.MethodGet,
			"/v1/lab/commands/"+id+"?wait=30", nil, &result)
		if err != nil {
			if errors.Is(ctx.Err(), context.DeadlineExceeded) {
				return result, nil, fmt.Errorf("board did not answer within %d s", int(limit.Seconds()))
			}
			return result, nil, err
		}
		switch result.Status {
		case "done":
			if result.OK != nil && !*result.OK {
				return result, raw, errors.New(result.Error)
			}
			return result, raw, nil
		case "failed", "expired":
			reason := result.Error
			if reason == "" {
				reason = result.Status
			}
			return result, raw, errors.New(reason)
		case "queued", "delivered":
			// The server long-polls for up to 30 seconds. Never repeat the command.
			if ctx.Err() != nil {
				return result, raw, errors.New("timeout")
			}
		default:
			return result, raw, errors.New("invalid lab command status")
		}
	}
}

func (c *labClient) command(ctx context.Context, board, kind string, args any) (commandResult, []byte, error) {
	id, err := c.beginCommand(ctx, board, kind, args)
	if err != nil {
		return commandResult{}, nil, err
	}
	return c.awaitCommand(ctx, id)
}

func (c *labClient) getState(ctx context.Context, board string) (map[string]any, []byte, error) {
	code, raw, _, err := c.request(ctx, http.MethodGet, "/v1/lab/boards/"+board+"/state", nil, 2<<20)
	if err != nil {
		return nil, nil, err
	}
	if code != http.StatusOK {
		return nil, nil, errorCode(code, raw)
	}
	var data map[string]any
	if json.Unmarshal(raw, &data) != nil || data == nil {
		return nil, nil, errors.New("invalid board state")
	}
	return data, raw, nil
}

func (c *labClient) jpeg(ctx context.Context, route string, limit int64) ([]byte, http.Header, error) {
	code, data, header, err := c.request(ctx, http.MethodGet, route, nil, limit)
	if err != nil {
		return nil, nil, err
	}
	if code != http.StatusOK {
		return nil, nil, errorCode(code, data)
	}
	if len(data) < 3 || !bytes.Equal(data[:3], []byte{0xff, 0xd8, 0xff}) {
		return nil, nil, errors.New("invalid jpeg")
	}
	return data, header, nil
}

func writeJPEG(path string, data []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return err
	}
	return os.WriteFile(path, data, 0600)
}

func (c *labClient) shot(ctx context.Context, board, output string) (string, commandResult, []byte, error) {
	result, raw, err := c.command(ctx, board, "shot", map[string]any{})
	if err != nil {
		return "", result, raw, err
	}
	if result.Shot == "" || result.Shot != "/v1/lab/shots/"+result.ID {
		return "", result, raw, errors.New("shot not found")
	}
	jpg, _, err := c.jpeg(ctx, result.Shot, maxFullJPEG)
	if err != nil {
		return "", result, raw, err
	}
	if output == "" {
		output = filepath.Join(c.root, "shots", board[:8]+"-"+localTime(c.now()).Format("20060102-150405")+".jpg")
	}
	if err := writeJPEG(output, jpg); err != nil {
		return "", result, raw, errors.New("shot save failed")
	}
	return output, result, raw, nil
}

func (c *labClient) upload(ctx context.Context, board, name string) (string, []byte, error) {
	file, err := os.Open(name)
	if err != nil {
		return "", nil, errors.New("file not found")
	}
	defer file.Close()
	extension := strings.TrimPrefix(strings.ToLower(filepath.Ext(name)), ".")
	if extension == "" {
		return "", nil, errors.New("file extension missing")
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.base+
		"/v1/lab/boards/"+board+"/material?ext="+url.QueryEscape(extension), file)
	if err != nil {
		return "", nil, errors.New("lab request failed")
	}
	req.Header.Set("Authorization", "Bearer "+c.token)
	req.Header.Set("Content-Type", "application/octet-stream")
	resp, err := c.http.Do(req)
	if err != nil {
		return "", nil, errors.New("lab request failed")
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return "", nil, errors.New("invalid material response")
	}
	if resp.StatusCode != http.StatusCreated {
		return "", nil, errorCode(resp.StatusCode, raw)
	}
	var material struct {
		MaterialID string `json:"materialId"`
	}
	if json.Unmarshal(raw, &material) != nil || !validLabID(material.MaterialID) {
		return "", nil, errors.New("invalid material response")
	}
	return material.MaterialID, raw, nil
}

func localTime(t time.Time) time.Time {
	loc, err := time.LoadLocation("Europe/Istanbul")
	if err != nil {
		loc = time.FixedZone("TRT", 3*3600)
	}
	return t.In(loc)
}

func parseGlobals(args []string) (board string, jsonOutput bool, tail []string, err error) {
	for i := 0; i < len(args); i++ {
		switch args[i] {
		case "--json":
			jsonOutput = true
		case "--board":
			if i+1 >= len(args) {
				return "", false, nil, errors.New("missing --board value")
			}
			i++
			board = args[i]
		default:
			tail = append(tail, args[i])
		}
	}
	return
}

func parseOptions(args []string, defaults map[string]string) ([]string, map[string]string, error) {
	options := make(map[string]string, len(defaults))
	maps.Copy(options, defaults)
	var positional []string
	for i := 0; i < len(args); i++ {
		if _, found := options[args[i]]; found {
			if i+1 >= len(args) {
				return nil, nil, errors.New("missing option value")
			}
			i++
			options[args[i-1]] = args[i]
		} else if strings.HasPrefix(args[i], "-") {
			return nil, nil, errors.New("unknown option")
		} else {
			positional = append(positional, args[i])
		}
	}
	return positional, options, nil
}

// rootAnswer is tahtapilot-root's answer (board/tahtapilot-root).
type rootAnswer struct {
	Exit      *int   `json:"exit"`
	Signal    *int   `json:"signal"`
	TimedOut  bool   `json:"timedOut"`
	Stdout    string `json:"stdout"`
	Stderr    string `json:"stderr"`
	Truncated bool   `json:"truncated"`
	PipeOpen  bool   `json:"pipeOpen"`
	Error     string `json:"error"`
}

// rootCommand runs one command as root on the board (owner decision
// 2026-12-17) and exits with the command's own exit status.
func rootCommand(ctx context.Context, client *labClient, board string, rest []string, out io.Writer, asJSON bool) (int, error) {
	// Options only before the command, which may have its own dashes; "--" ends them.
	timeout := "60"
	for len(rest) > 0 {
		if rest[0] == "--" {
			rest = rest[1:]
			break
		}
		if rest[0] != "--timeout" {
			break
		}
		if len(rest) < 2 {
			return 1, errors.New("missing option value")
		}
		timeout, rest = rest[1], rest[2:]
	}
	seconds, err := strconv.Atoi(timeout)
	if err != nil || seconds < 1 || seconds > 300 {
		return 1, errors.New("invalid timeout")
	}
	cmd := strings.Join(rest, " ")
	if strings.TrimSpace(cmd) == "" {
		return 1, errors.New("root requires a command")
	}
	id, err := client.beginCommand(ctx, board, "root", map[string]any{"cmd": cmd, "timeoutS": seconds})
	if err != nil {
		return 1, err
	}
	result, raw, err := client.awaitCommandWithin(ctx, id, time.Duration(seconds+60)*time.Second)
	if err != nil {
		// Never resent: an unanswered command may still have run (or restarted the service).
		return 1, fmt.Errorf("%w; the command may have run, see journal", err)
	}
	if asJSON {
		printJSON(out, raw)
		return 0, nil
	}
	var answer rootAnswer
	if json.Unmarshal(result.Data, &answer) != nil {
		return 1, errors.New("invalid root answer")
	}
	if answer.Error != "" {
		return 1, errors.New(answer.Error)
	}
	fmt.Fprint(out, answer.Stdout)
	if answer.Stderr != "" {
		fmt.Fprint(out, answer.Stderr)
	}
	if answer.TimedOut {
		printLine(out, "[süre doldu, komut durduruldu]")
	}
	if answer.Truncated {
		printLine(out, "[çıktı kısaltıldı]")
	}
	if answer.PipeOpen && !answer.TimedOut {
		printLine(out, "[arka planda süren bir süreç çıktıyı açık tuttu; gelen kadarı yazıldı]")
	}
	if answer.Exit == nil {
		if answer.Signal != nil {
			printLine(out, fmt.Sprintf("[komut %d sinyaliyle bitti]", *answer.Signal))
		}
		return 1, nil
	}
	return *answer.Exit, nil
}

func printLine(out io.Writer, text string) { fmt.Fprintln(out, text) }
func printJSON(out io.Writer, raw []byte)  { printLine(out, strings.TrimSpace(string(raw))) }

type fieldResult struct {
	Acks      struct{ Count, P50, P95, Max int64 }
	BoardGaps struct {
		Count, LongestS int64
		Last            []struct{ At, S int64 }
	}
	PhoneReady struct{ P95 int64 }
	Selftests  []struct {
		OK     bool
		Failed []string
	}
}

func printField(out io.Writer, result fieldResult) {
	printLine(out, fmt.Sprintf("Onay: %d adet, p50 %d ms, p95 %d ms, en çok %d ms", result.Acks.Count, result.Acks.P50, result.Acks.P95, result.Acks.Max))
	printLine(out, fmt.Sprintf("Kopma: %d kez, en uzun %d sn", result.BoardGaps.Count, result.BoardGaps.LongestS))
	printLine(out, fmt.Sprintf("Telefon hazır: p95 %d ms", result.PhoneReady.P95))
	selftest := fmt.Sprintf("Öz sınama: %d kez", len(result.Selftests))
	if len(result.Selftests) > 0 {
		latest := result.Selftests[0]
		if latest.OK {
			selftest += ", son: geçti"
		} else {
			selftest += ", son: kaldı (" + strings.Join(latest.Failed, ",") + ")"
		}
	}
	printLine(out, selftest)
	for _, gap := range result.BoardGaps.Last[:min(len(result.BoardGaps.Last), 10)] {
		printLine(out, fmt.Sprintf("%s TRT  %d sn", localTime(time.UnixMilli(gap.At)).Format("2006-01-02 15:04"), gap.S))
	}
}

func printCommand(out io.Writer, result commandResult, raw []byte, asJSON bool) {
	if asJSON {
		printJSON(out, raw)
		return
	}
	if result.Kind == "probe" {
		var formatted bytes.Buffer
		if json.Indent(&formatted, result.Data, "", "  ") == nil {
			printJSON(out, formatted.Bytes())
			return
		}
	}
	if result.Kind == "journal" {
		var body struct {
			Lines []string `json:"lines"`
		}
		if json.Unmarshal(result.Data, &body) == nil && body.Lines != nil {
			for _, line := range body.Lines {
				printLine(out, line)
			}
			return
		}
	}
	if result.Kind == "logs" {
		var body struct {
			Lines []json.RawMessage `json:"lines"`
		}
		if json.Unmarshal(result.Data, &body) == nil && body.Lines != nil {
			for _, line := range body.Lines {
				printJSON(out, line)
			}
			return
		}
	}
	if len(result.Data) > 0 && string(result.Data) != "null" {
		printJSON(out, result.Data)
	} else {
		printLine(out, "ok")
	}
}

func failCode(err error) int {
	if err != nil && err.Error() == "no board online" {
		return 3
	}
	return 1
}

func execute(ctx context.Context, args []string, out io.Writer, cfg runtimeConfig) (int, error) {
	client, err := newLabClient(cfg)
	if err != nil {
		if err.Error() == "lab token not found" {
			return 2, err
		}
		return 1, err
	}
	requested, asJSON, tail, err := parseGlobals(args)
	if err != nil {
		return 1, err
	}
	if len(tail) == 0 {
		return 1, errors.New("command required")
	}
	verb := tail[0]
	rest := tail[1:]
	if verb == "boards" {
		if len(rest) != 0 {
			return 1, errors.New("boards takes no arguments")
		}
		boards, raw, err := client.listBoards(ctx)
		if err != nil {
			return 1, err
		}
		if asJSON {
			printJSON(out, raw)
			return 0, nil
		}
		for _, b := range boards {
			printLine(out, fmt.Sprintf("%s %s online=%t version=%s polls=%d", b.Short, b.Name, b.Online, b.Version, b.Polls))
		}
		return 0, nil
	}
	board, err := client.selectBoard(ctx, requested)
	if err != nil {
		return failCode(err), err
	}
	switch verb {
	case "field":
		positionals, opts, err := parseOptions(rest, map[string]string{"--hours": "24"})
		if err != nil {
			return 1, err
		}
		hours, err := strconv.Atoi(opts["--hours"])
		if err != nil || hours < 1 || hours > 168 || len(positionals) != 0 {
			return 1, errors.New("invalid hours")
		}
		var result fieldResult
		raw, err := client.jsonRequest(ctx, http.MethodGet, "/v1/lab/boards/"+board.Board+"/field?hours="+strconv.Itoa(hours), nil, &result)
		if err != nil {
			return 1, err
		}
		if asJSON {
			printJSON(out, raw)
		} else {
			printField(out, result)
		}
		return 0, nil
	case "state":
		if len(rest) != 0 {
			return 1, errors.New("state takes no arguments")
		}
		_, raw, err := client.getState(ctx, board.Board)
		if err != nil {
			return 1, err
		}
		printJSON(out, raw)
		return 0, nil
	case "info", "selftest", "reload", "probe", "logs", "journal", "press", "intent":
		kind := verb
		var payload any = map[string]any{}
		switch verb {
		case "info", "selftest", "reload", "probe":
			if len(rest) != 0 {
				return 1, errors.New("unexpected arguments")
			}
		case "logs", "journal":
			positionals, options, err := parseOptions(rest, map[string]string{"--lines": "200"})
			if err != nil {
				return 1, err
			}
			if len(positionals) != 0 {
				return 1, errors.New("unexpected logs arguments")
			}
			n, err := strconv.Atoi(options["--lines"])
			if err != nil || n < 1 || n > 500 {
				return 1, errors.New("invalid lines")
			}
			payload = map[string]any{"lines": n}
		case "press":
			if len(rest) != 1 {
				return 1, errors.New("press requires one target")
			}
			payload = map[string]any{"target": rest[0]}
		case "intent":
			if len(rest) < 1 || len(rest) > 2 {
				return 1, errors.New("intent requires type and optional JSON args")
			}
			var arguments map[string]any = map[string]any{}
			if len(rest) == 2 {
				if json.Unmarshal([]byte(rest[1]), &arguments) != nil || arguments == nil {
					return 1, errors.New("invalid intent args")
				}
			}
			payload = map[string]any{"type": rest[0], "args": arguments}
		}
		result, raw, err := client.command(ctx, board.Board, kind, payload)
		if err != nil {
			return 1, err
		}
		printCommand(out, result, raw, asJSON)
		return 0, nil
	case "root":
		return rootCommand(ctx, client, board.Board, rest, out, asJSON)
	case "send":
		if len(rest) != 1 {
			return 1, errors.New("send requires a file")
		}
		id, raw, err := client.upload(ctx, board.Board, rest[0])
		if err != nil {
			return 1, err
		}
		if asJSON {
			printJSON(out, raw)
		} else {
			printLine(out, id)
		}
		return 0, nil
	case "shot":
		positional, opts, err := parseOptions(rest, map[string]string{"-o": ""})
		if err != nil {
			return 1, err
		}
		if len(positional) != 0 {
			return 1, errors.New("unexpected shot arguments")
		}
		file, _, raw, err := client.shot(ctx, board.Board, opts["-o"])
		if err != nil {
			return 1, err
		}
		if asJSON {
			printJSON(out, raw)
		} else {
			printLine(out, file)
		}
		return 0, nil
	case "live":
		positional, opts, err := parseOptions(rest, map[string]string{"-o": "", "--seconds": "60"})
		if err != nil {
			return 1, err
		}
		if len(positional) != 0 {
			return 1, errors.New("unexpected live arguments")
		}
		seconds, err := strconv.Atoi(opts["--seconds"])
		if err != nil || seconds < 0 || seconds > 600 {
			return 1, errors.New("invalid seconds")
		}
		if err := client.live(ctx, board.Board, seconds, opts["-o"], out); err != nil {
			return 1, err
		}
		return 0, nil
	case "run":
		positionals, opts, err := parseOptions(rest, map[string]string{"-o": ""})
		if err != nil {
			return 1, err
		}
		if len(positionals) != 1 {
			return 1, errors.New("run requires one scenario JSON file")
		}
		if err := client.runScenario(ctx, board, positionals[0], opts["-o"], out); err != nil {
			return 1, err
		}
		return 0, nil
	default:
		return 1, fmt.Errorf("unknown command: %s", verb)
	}
}
