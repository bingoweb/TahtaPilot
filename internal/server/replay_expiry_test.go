package server

import (
	"encoding/binary"
	"strconv"
	"testing"
	"time"
)

func replayCacheForTest() *Server {
	return &Server{auth: boardAuthState{seen: make(map[replayKey]time.Time)}}
}

func cacheTestKey(i int) replayKey {
	key := replayKey{board: "fixture"}
	binary.LittleEndian.PutUint64(key.signature[:], uint64(i))
	return key
}

func TestReplayCacheExpiryOrderAndInclusiveBoundary(t *testing.T) {
	t.Parallel()
	s := replayCacheForTest()
	at := time.Date(2026, 10, 17, 12, 0, 0, 0, time.UTC)
	// Requests may finish signature verification in a different order from
	// their clock samples. An arrival-order FIFO would retain the earlier key.
	later, earlier := cacheTestKey(1), cacheTestKey(2)
	s.rememberRequest(later, at.Add(10*time.Second))
	s.rememberRequest(earlier, at)
	boundary := at.Add(6 * time.Minute)
	if accepted, full := s.rememberRequest(earlier, boundary); accepted || full {
		t.Fatal("six-minute boundary must still reject a duplicate")
	}
	if len(s.auth.seen) != 2 {
		t.Fatal("a live signature was evicted at the inclusive boundary")
	}
	if accepted, full := s.rememberRequest(cacheTestKey(3), boundary.Add(time.Nanosecond)); !accepted || full {
		t.Fatal("fresh request was not accepted after the earliest expiry")
	}
	if _, exists := s.auth.seen[earlier]; exists {
		t.Fatal("expired key was retained behind a later deadline")
	}
	if _, exists := s.auth.seen[later]; !exists || len(s.auth.seen) != 2 {
		t.Fatal("cleanup removed a live key")
	}
}

func BenchmarkReplayCacheDuplicate(b *testing.B) {
	for _, size := range []int{1, 16384} {
		b.Run(strconv.Itoa(size), func(b *testing.B) {
			s := replayCacheForTest()
			at := time.Date(2026, 10, 17, 12, 0, 0, 0, time.UTC)
			for i := range size {
				s.rememberRequest(cacheTestKey(i), at)
			}
			key := cacheTestKey(0)
			b.ReportAllocs()
			b.ResetTimer()
			for b.Loop() {
				if accepted, full := s.rememberRequest(key, at); accepted || full {
					b.Fatal("duplicate request was accepted")
				}
			}
		})
	}
}

func BenchmarkReplayCacheTurnover(b *testing.B) {
	for _, size := range []int{1, 16384} {
		b.Run(strconv.Itoa(size), func(b *testing.B) {
			s := replayCacheForTest()
			at := time.Date(2026, 10, 17, 12, 0, 0, 0, time.UTC)
			deadlines := make([]time.Time, size)
			for i := range size {
				arrival := at.Add(time.Duration(i) * time.Microsecond)
				s.rememberRequest(cacheTestKey(i), arrival)
				deadlines[i] = arrival.Add(6 * time.Minute)
			}
			b.ReportAllocs()
			b.ResetTimer()
			for i := 0; b.Loop(); i++ {
				// Expire one oldest signature and insert one new signature while
				// retaining the entire remaining live population.
				index := i % size
				now := deadlines[index].Add(time.Nanosecond)
				deadlines[index] = now.Add(6 * time.Minute)
				if accepted, full := s.rememberRequest(cacheTestKey(size+i), now); !accepted || full {
					b.Fatal("cache turnover rejected a fresh signature")
				}
			}
			b.StopTimer()
			if len(s.auth.seen) != size {
				b.Fatal("turnover did not preserve the live population")
			}
		})
	}
}
