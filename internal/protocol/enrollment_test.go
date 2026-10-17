package protocol

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

func TestEnrollmentFixtures(t *testing.T) {
	t.Parallel()
	data, err := os.ReadFile(filepath.Join("..", "..", "contracts", "fixtures", "enrollment.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases []struct {
		Name, Kind string
		Valid      bool
		Value      json.RawMessage
	}
	if err := json.Unmarshal(data, &cases); err != nil {
		t.Fatal(err)
	}
	if len(cases) == 0 {
		t.Fatal("no enrollment fixtures")
	}
	for _, tt := range cases {
		t.Run(tt.Name, func(t *testing.T) {
			var err error
			switch tt.Kind {
			case "request":
				_, err = DecodeEnrollmentRequest(tt.Value)
			case "response":
				_, err = DecodeEnrollmentResponse(tt.Value)
			default:
				t.Fatalf("unknown fixture kind %q", tt.Kind)
			}
			if (err == nil) != tt.Valid {
				t.Fatalf("valid=%v; error=%v", tt.Valid, err)
			}
		})
	}
}
