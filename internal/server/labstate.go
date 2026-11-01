package server

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

// applyStatePatch applies the supported JSON Patch operations to an isolated
// copy; even a failed later operation leaves the original state untouched.
func applyStatePatch(doc any, ops []protocol.PatchOp) (any, error) {
	data, err := json.Marshal(doc)
	if err != nil {
		return nil, fmt.Errorf("copy state: %w", err)
	}
	var next any
	if err := json.Unmarshal(data, &next); err != nil {
		return nil, fmt.Errorf("decode copied state: %w", err)
	}
	for _, op := range ops {
		if op.Op != "add" && op.Op != "replace" && op.Op != "remove" {
			return nil, fmt.Errorf("unsupported patch operation %q", op.Op)
		}
		var value any
		if op.Op != "remove" {
			if len(op.Value) == 0 {
				return nil, fmt.Errorf("patch %s missing value", op.Op)
			}
			if err := json.Unmarshal(op.Value, &value); err != nil {
				return nil, fmt.Errorf("invalid patch value: %w", err)
			}
		}
		if op.Path == "" {
			if op.Op == "remove" {
				return nil, fmt.Errorf("cannot remove root document")
			}
			next = value
			continue
		}
		if !strings.HasPrefix(op.Path, "/") {
			return nil, fmt.Errorf("patch path must begin with /")
		}
		tokens := strings.Split(op.Path[1:], "/")
		for i, token := range tokens {
			for j := 0; j < len(token); j++ {
				if token[j] == '~' {
					if j+1 == len(token) || (token[j+1] != '0' && token[j+1] != '1') {
						return nil, fmt.Errorf("invalid JSON Pointer escape")
					}
					j++
				}
			}
			tokens[i] = strings.ReplaceAll(strings.ReplaceAll(token, "~1", "/"), "~0", "~")
		}
		next, err = patchStateNode(next, tokens, op.Op, value)
		if err != nil {
			return nil, err
		}
	}
	return next, nil
}

func patchStateNode(doc any, tokens []string, operation string, value any) (any, error) {
	key := tokens[0]
	last := len(tokens) == 1
	switch current := doc.(type) {
	case map[string]any:
		child, exists := current[key]
		if !last {
			if !exists {
				return nil, fmt.Errorf("patch parent %q missing", key)
			}
			updated, err := patchStateNode(child, tokens[1:], operation, value)
			if err != nil {
				return nil, err
			}
			current[key] = updated
			return current, nil
		}
		switch operation {
		case "add":
			current[key] = value
		case "replace", "remove":
			if !exists {
				return nil, fmt.Errorf("patch member %q missing", key)
			}
			if operation == "replace" {
				current[key] = value
			} else {
				delete(current, key)
			}
		}
		return current, nil
	case []any:
		if key == "-" {
			if operation == "add" && last {
				return append(current, value), nil
			}
			return nil, fmt.Errorf("array append only supports add")
		}
		if key == "" || (len(key) > 1 && key[0] == '0') {
			return nil, fmt.Errorf("invalid array index %q", key)
		}
		for i := 0; i < len(key); i++ {
			if key[i] < '0' || key[i] > '9' {
				return nil, fmt.Errorf("invalid array index %q", key)
			}
		}
		index, err := strconv.Atoi(key)
		if err != nil || index < 0 {
			return nil, fmt.Errorf("invalid array index %q", key)
		}
		if !last {
			if index >= len(current) {
				return nil, fmt.Errorf("array parent index out of range")
			}
			updated, err := patchStateNode(current[index], tokens[1:], operation, value)
			if err != nil {
				return nil, err
			}
			current[index] = updated
			return current, nil
		}
		switch operation {
		case "add":
			if index > len(current) {
				return nil, fmt.Errorf("array insertion index out of range")
			}
			current = append(current, nil)
			copy(current[index+1:], current[index:])
			current[index] = value
		case "replace", "remove":
			if index >= len(current) {
				return nil, fmt.Errorf("array index out of range")
			}
			if operation == "replace" {
				current[index] = value
			} else {
				current = append(current[:index], current[index+1:]...)
			}
		}
		return current, nil
	default:
		return nil, fmt.Errorf("patch parent is not an object or array")
	}
}
