package server

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"time"
)

// Lab command timing (ADR 0014, card 1.31).
const (
	labResendAfter   = 120 * time.Second
	labMaxDeliveries = 3
	labQueuedMaxAge  = 10 * time.Minute
	labMaxPerPoll    = 8
	labRowRetention  = 30 * 24 * time.Hour
	labShotRetention = 24 * time.Hour
)

var errLabNotFound = errors.New("lab command not found")

type labCommand struct {
	ID          string
	Board       string
	Kind        string
	Args        json.RawMessage
	CreatedAt   int64
	DeliveredAt sql.NullInt64
	Attempts    int
	DoneAt      sql.NullInt64
	OK          sql.NullBool
	Error       sql.NullString
	Data        sql.NullString
}

func (c labCommand) status() string {
	switch {
	case c.DoneAt.Valid && c.Error.Valid && c.Error.String == "expired":
		return "expired"
	case c.DoneAt.Valid && c.OK.Valid && c.OK.Bool:
		return "done"
	case c.DoneAt.Valid:
		return "failed"
	case c.DeliveredAt.Valid:
		return "delivered"
	default:
		return "queued"
	}
}

func (s *Server) labInsert(ctx context.Context, c labCommand) error {
	var delivered any
	if c.DeliveredAt.Valid {
		delivered = c.DeliveredAt.Int64
	}
	_, err := s.db.ExecContext(ctx,
		"INSERT INTO lab_commands (id, board_id, kind, args, created_at, delivered_at, attempts) VALUES (?, ?, ?, ?, ?, ?, ?)",
		c.ID, c.Board, c.Kind, string(c.Args), c.CreatedAt, delivered, c.Attempts)
	return err
}

func (s *Server) labGet(ctx context.Context, id string) (labCommand, error) {
	var c labCommand
	var args string
	err := s.db.QueryRowContext(ctx,
		"SELECT id, board_id, kind, args, created_at, delivered_at, attempts, done_at, ok, error, data FROM lab_commands WHERE id = ?", id).
		Scan(&c.ID, &c.Board, &c.Kind, &args, &c.CreatedAt, &c.DeliveredAt, &c.Attempts, &c.DoneAt, &c.OK, &c.Error, &c.Data)
	if errors.Is(err, sql.ErrNoRows) {
		return labCommand{}, errLabNotFound
	}
	if err != nil {
		return labCommand{}, err
	}
	c.Args = json.RawMessage(args)
	if s.labExpireIfDue(ctx, &c) {
		return c, nil
	}
	return c, nil
}

// labRootAnswerWait is how long a delivered root command may stay
// unanswered: its own time limit and a minute for the answer to arrive.
func labRootAnswerWait(args json.RawMessage) time.Duration {
	var a struct {
		TimeoutS int `json:"timeoutS"`
	}
	if json.Unmarshal(args, &a) != nil || a.TimeoutS < 1 || a.TimeoutS > labRootMaxSeconds {
		a.TimeoutS = labRootMaxSeconds
	}
	return time.Duration(a.TimeoutS)*time.Second + time.Minute
}

// labExpireIfDue marks a command expired when it can no longer be delivered.
func (s *Server) labExpireIfDue(ctx context.Context, c *labCommand) bool {
	if c.DoneAt.Valid {
		return false
	}
	now := s.now()
	due := false
	if !c.DeliveredAt.Valid {
		due = now.Sub(time.Unix(c.CreatedAt, 0)) > labQueuedMaxAge
	} else if c.Kind == "root" {
		due = now.Sub(time.Unix(c.DeliveredAt.Int64, 0)) >= labRootAnswerWait(c.Args)
	} else if c.Kind != "intent" {
		due = c.Attempts >= labMaxDeliveries && now.Sub(time.Unix(c.DeliveredAt.Int64, 0)) >= labResendAfter
	} else {
		due = now.Sub(time.Unix(c.DeliveredAt.Int64, 0)) >= labResendAfter
	}
	if !due {
		return false
	}
	if _, err := s.db.ExecContext(ctx,
		"UPDATE lab_commands SET done_at = ?, ok = 0, error = 'expired' WHERE id = ? AND done_at IS NULL", now.Unix(), c.ID); err != nil {
		return false
	}
	c.DoneAt = sql.NullInt64{Int64: now.Unix(), Valid: true}
	c.OK = sql.NullBool{Bool: false, Valid: true}
	c.Error = sql.NullString{String: "expired", Valid: true}
	s.labWaiters.notify(c.ID)
	return true
}

// labDue returns the board's commands to deliver on this poll (non-intent,
// undelivered or due for resend), oldest first, and marks them delivered.
func (s *Server) labDue(ctx context.Context, board string) ([]json.RawMessage, error) {
	rows, err := s.db.QueryContext(ctx,
		"SELECT id, board_id, kind, args, created_at, delivered_at, attempts FROM lab_commands WHERE board_id = ? AND done_at IS NULL AND kind != 'intent' ORDER BY created_at, id",
		board)
	if err != nil {
		return nil, err
	}
	var all []labCommand
	for rows.Next() {
		var c labCommand
		var args string
		if err := rows.Scan(&c.ID, &c.Board, &c.Kind, &args, &c.CreatedAt, &c.DeliveredAt, &c.Attempts); err != nil {
			_ = rows.Close()
			return nil, err
		}
		c.Args = json.RawMessage(args)
		all = append(all, c)
	}
	if err := rows.Close(); err != nil {
		return nil, err
	}
	now := s.now()
	out := []json.RawMessage{}
	for _, c := range all {
		if len(out) >= labMaxPerPoll {
			break
		}
		if s.labExpireIfDue(ctx, &c) {
			continue
		}
		// A root command is never resent: it may have restarted the service
		// that would have answered, and a second run is a second effect.
		if c.DeliveredAt.Valid && (c.Kind == "root" || now.Sub(time.Unix(c.DeliveredAt.Int64, 0)) < labResendAfter) {
			continue
		}
		if _, err := s.db.ExecContext(ctx,
			"UPDATE lab_commands SET delivered_at = ?, attempts = attempts + 1 WHERE id = ? AND done_at IS NULL", now.Unix(), c.ID); err != nil {
			return nil, err
		}
		item, err := json.Marshal(map[string]any{"id": c.ID, "kind": c.Kind, "args": c.Args, "at": c.CreatedAt})
		if err != nil {
			return nil, err
		}
		out = append(out, item)
	}
	return out, nil
}

// labFinish stores a result once; a repeated result for a finished command is ignored.
func (s *Server) labFinish(ctx context.Context, id, board string, ok bool, code string, data json.RawMessage) error {
	var owner string
	err := s.db.QueryRowContext(ctx, "SELECT board_id FROM lab_commands WHERE id = ?", id).Scan(&owner)
	if errors.Is(err, sql.ErrNoRows) || (err == nil && owner != board) {
		return errLabNotFound
	}
	if err != nil {
		return err
	}
	var errText, dataText any
	if code != "" {
		errText = code
	}
	if len(data) > 0 {
		dataText = string(data)
	}
	if _, err := s.db.ExecContext(ctx,
		"UPDATE lab_commands SET done_at = ?, ok = ?, error = ?, data = ? WHERE id = ? AND done_at IS NULL",
		s.now().Unix(), ok, errText, dataText, id); err != nil {
		return err
	}
	s.labWaiters.notify(id)
	return nil
}
