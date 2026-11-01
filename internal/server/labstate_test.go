package server

import (
	"encoding/json"
	"reflect"
	"testing"

	"github.com/taylansoylu/tahtapilot/internal/protocol"
)

func patchDoc(t *testing.T, raw string) any {
	t.Helper()
	var doc any
	if err := json.Unmarshal([]byte(raw), &doc); err != nil {
		t.Fatal(err)
	}
	return doc
}

func TestPatchReplaceAddRemove(t *testing.T) {
	doc := patchDoc(t, `{"scene":{"kind":"idle","temp":true},"overlays":{"timer":null}}`)
	ops := []protocol.PatchOp{
		{Op: "replace", Path: "/scene/kind", Value: json.RawMessage(`"attention"`)},
		{Op: "add", Path: "/scene/message", Value: json.RawMessage(`"Ready"`)},
		{Op: "remove", Path: "/scene/temp"},
		{Op: "replace", Path: "/overlays/timer", Value: json.RawMessage(`{"status":"running"}`)},
	}
	got, err := applyStatePatch(doc, ops)
	if err != nil {
		t.Fatal(err)
	}
	want := patchDoc(t, `{"scene":{"kind":"attention","message":"Ready"},"overlays":{"timer":{"status":"running"}}}`)
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("patched document = %#v, want %#v", got, want)
	}
	if !reflect.DeepEqual(doc, patchDoc(t, `{"scene":{"kind":"idle","temp":true},"overlays":{"timer":null}}`)) {
		t.Fatal("input document mutated")
	}
	root, err := applyStatePatch(got, []protocol.PatchOp{{Op: "replace", Path: "", Value: json.RawMessage(`{"new":true}`)}})
	if err != nil || !reflect.DeepEqual(root, patchDoc(t, `{"new":true}`)) {
		t.Fatalf("replace root = %#v %v", root, err)
	}
	root, err = applyStatePatch(got, []protocol.PatchOp{{Op: "add", Path: "", Value: json.RawMessage(`[1,2]`)}})
	if err != nil || !reflect.DeepEqual(root, patchDoc(t, `[1,2]`)) {
		t.Fatalf("add root = %#v %v", root, err)
	}
}

func TestPatchPointerEscapes(t *testing.T) {
	doc := patchDoc(t, `{"a/b":{"m~n":1}}`)
	got, err := applyStatePatch(doc, []protocol.PatchOp{
		{Op: "replace", Path: "/a~1b/m~0n", Value: json.RawMessage("2")},
		{Op: "add", Path: "/a~1b/a~01", Value: json.RawMessage("3")},
	})
	if err != nil {
		t.Fatal(err)
	}
	want := patchDoc(t, `{"a/b":{"m~n":2,"a~1":3}}`)
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("pointer escapes = %#v, want %#v", got, want)
	}
}

func TestPatchArrayIndexAndAppend(t *testing.T) {
	doc := patchDoc(t, `{"items":["b","c"]}`)
	got, err := applyStatePatch(doc, []protocol.PatchOp{
		{Op: "add", Path: "/items/0", Value: json.RawMessage(`"a"`)},
		{Op: "add", Path: "/items/-", Value: json.RawMessage(`"d"`)},
		{Op: "replace", Path: "/items/2", Value: json.RawMessage(`"C"`)},
		{Op: "remove", Path: "/items/1"},
	})
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(got, patchDoc(t, `{"items":["a","C","d"]}`)) {
		t.Fatalf("array operations = %#v", got)
	}
	if _, err := applyStatePatch(doc, []protocol.PatchOp{{Op: "remove", Path: "/items/01"}}); err == nil {
		t.Fatal("array index with leading zero accepted")
	}
	if _, err := applyStatePatch(doc, []protocol.PatchOp{{Op: "add", Path: "/items/+1", Value: json.RawMessage(`"x"`)}}); err == nil {
		t.Fatal("signed array index accepted")
	}
}

func TestPatchErrorLeavesDocUnchanged(t *testing.T) {
	initial := `{"items":[1,2],"scene":{"kind":"idle"}}`
	cases := []protocol.PatchOp{
		{Op: "remove", Path: ""},
		{Op: "add", Path: "/scene/missing"},
		{Op: "replace", Path: "/scene/missing", Value: json.RawMessage("0")},
		{Op: "remove", Path: "/items/4"},
		{Op: "add", Path: "/scene/missing/key", Value: json.RawMessage("0")},
		{Op: "add", Path: "/items/-/key", Value: json.RawMessage("0")},
		{Op: "move", Path: "/items/0", Value: json.RawMessage("0")},
		{Op: "add", Path: "scene/key", Value: json.RawMessage("0")},
		{Op: "add", Path: "/scene/~3", Value: json.RawMessage("0")},
	}
	for _, op := range cases {
		doc := patchDoc(t, initial)
		if got, err := applyStatePatch(doc, []protocol.PatchOp{
			{Op: "add", Path: "/scene/temporary", Value: json.RawMessage("true")},
			op,
		}); err == nil {
			t.Errorf("accepted invalid operation %+v, got %#v", op, got)
		}
		if !reflect.DeepEqual(doc, patchDoc(t, initial)) {
			t.Fatalf("invalid %+v changed input document", op)
		}
	}
}
