package server

import (
	"database/sql"
	"net/http"
)

type labDevice struct {
	ID         string `json:"id"`
	Name       string `json:"name"`
	ApprovedAt int64  `json:"approvedAt"`
	RevokedAt  *int64 `json:"revokedAt"`
	HoldsLease bool   `json:"holdsLease"`
	LastSeenAt *int64 `json:"lastSeenAt,omitempty"`
}

func (s *Server) handleLabDevices(w http.ResponseWriter, r *http.Request) (string, string) {
	board := r.PathValue("board")
	ctx := r.Context()
	if !s.labBoardExists(ctx, board) {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, ""
	}
	rows, err := s.db.QueryContext(ctx, `SELECT d.id, d.name, d.approved_at, d.revoked_at,
		EXISTS (SELECT 1 FROM leases l WHERE l.board_id = d.board_id AND l.device_id = d.id AND l.ended_at IS NULL)
		FROM devices d WHERE d.board_id = ? ORDER BY d.approved_at DESC, d.rowid DESC`, board)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, ""
	}
	defer rows.Close()
	devices := make([]labDevice, 0)
	for rows.Next() {
		var device labDevice
		var revoked sql.NullInt64
		if err := rows.Scan(&device.ID, &device.Name, &device.ApprovedAt, &revoked, &device.HoldsLease); err != nil {
			writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
			return board, ""
		}
		if revoked.Valid {
			device.RevokedAt = &revoked.Int64
		}
		devices = append(devices, device)
	}
	if err := rows.Err(); err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
		return board, ""
	}
	_ = rows.Close()

	s.controllers.mu.Lock()
	active := s.controllers.active[board]
	now := s.now().Unix()
	for i := range devices {
		if active != nil && active.deviceID == devices[i].ID {
			devices[i].LastSeenAt = &now
		} else if gone, ok := s.controllers.gone[devices[i].ID]; ok {
			at := gone.Unix()
			devices[i].LastSeenAt = &at
		}
	}
	s.controllers.mu.Unlock()
	writeJSON(w, http.StatusOK, map[string][]labDevice{"devices": devices})
	return board, ""
}

func (s *Server) handleLabRevokeDevice(w http.ResponseWriter, r *http.Request) (string, string) {
	board, device := r.PathValue("board"), r.PathValue("device")
	if device == "" {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return board, ""
	}
	count, err := s.revokeDevices(r.Context(), board, device)
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
	} else if count == 0 {
		writeJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
	} else {
		w.WriteHeader(http.StatusNoContent)
	}
	return board, ""
}
