//go:build !cgo || (!darwin && !linux) || (!amd64 && !arm64)

package dotenvx_test

import (
	"github.com/dotenvx/dotenvx/dotenvx-go"
	"strings"
	"testing"
)

func TestUnsupportedNativePlatformReturnsUsefulError(t *testing.T) {
	err := dotenvx.Load()
	if err == nil || !strings.Contains(err.Error(), "requires cgo") {
		t.Fatalf("Load() = %v, want a useful unsupported-platform error", err)
	}
}
