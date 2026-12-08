//go:build cgo && (darwin || linux) && (amd64 || arm64)

package dotenvx_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"strings"
	"testing"

	"github.com/dotenvx/dotenvx/dotenvx-go"
)

func TestLoadDefaultsToDotenv(t *testing.T) {
	useTempDirectory(t)
	writeFile(t, ".env", "DOTENVX_GO_TEST_HELLO=World\n")
	clearEnv(t, "DOTENVX_GO_TEST_HELLO")

	if err := dotenvx.Load(); err != nil {
		t.Fatal(err)
	}
	assertEnv(t, "DOTENVX_GO_TEST_HELLO", "World")
}

func TestLoadEncrypted(t *testing.T) {
	data, err := os.ReadFile("testdata/encrypted.json")
	if err != nil {
		t.Fatal(err)
	}
	var fixture struct {
		PrivateKey string
		PublicKey  string
		Ciphertext string
	}
	if err := json.Unmarshal(data, &fixture); err != nil {
		t.Fatal(err)
	}

	for _, keySource := range []string{"environment", "key file"} {
		t.Run(keySource, func(t *testing.T) {
			useTempDirectory(t)
			clearEnv(t, "DOTENVX_GO_TEST_SECRET")
			clearEnv(t, "DOTENV_PRIVATE_KEY")
			writeFile(t, ".env", fmt.Sprintf("DOTENV_PUBLIC_KEY=%q\nDOTENVX_GO_TEST_SECRET=%q\n", fixture.PublicKey, fixture.Ciphertext))
			if keySource == "environment" {
				t.Setenv("DOTENV_PRIVATE_KEY", fixture.PrivateKey)
			} else {
				writeFile(t, ".env.keys", "DOTENV_PRIVATE_KEY="+fixture.PrivateKey+"\n")
			}

			if err := dotenvx.Load(); err != nil {
				t.Fatal(err)
			}
			assertEnv(t, "DOTENVX_GO_TEST_SECRET", "World")
		})
	}
}

func useTempDirectory(t *testing.T) {
	t.Helper()
	cwd, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Chdir(t.TempDir()); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.Chdir(cwd); err != nil {
			t.Error(err)
		}
	})
	clearEnv(t, "DOTENV_FILE")
	clearEnv(t, "DOTENV_PATH")
	for _, entry := range os.Environ() {
		key, _, _ := strings.Cut(entry, "=")
		if key == "DOTENV_PRIVATE_KEY" || strings.HasPrefix(key, "DOTENV_PRIVATE_KEY_") {
			clearEnv(t, key)
		}
	}
	clearEnv(t, "DOTENV_CONVENTION")
	clearEnv(t, "DOTENV_CONFIG_CONVENTION")
	clearEnv(t, "DOTENV_IGNORE")
	clearEnv(t, "DOTENV_CONFIG_IGNORE")
	t.Setenv("DOTENV_QUIET", "true")
}

func clearEnv(t *testing.T, key string) {
	t.Helper()
	t.Setenv(key, "")
	if err := os.Unsetenv(key); err != nil {
		t.Fatal(err)
	}
}

func writeFile(t *testing.T, name, content string) {
	t.Helper()
	if err := os.WriteFile(name, []byte(content), 0o600); err != nil {
		t.Fatal(err)
	}
}

func assertEnv(t *testing.T, key, want string) {
	t.Helper()
	if got := os.Getenv(key); got != want {
		t.Errorf("%s = %q, want %q", key, got, want)
	}
}

func TestLoadMLKEM(t *testing.T) {
	data, err := os.ReadFile("testdata/mlkem768.json")
	if err != nil {
		t.Fatal(err)
	}
	var fixture struct{ PrivateKey, PublicKey, Ciphertext, Plaintext string }
	if err := json.Unmarshal(data, &fixture); err != nil {
		t.Fatal(err)
	}
	useTempDirectory(t)
	clearEnv(t, "HELLO")
	writeFile(t, ".env", fmt.Sprintf("DOTENV_PUBLIC_KEY=%q\nHELLO=%q\n", fixture.PublicKey, fixture.Ciphertext))
	writeFile(t, ".env.keys", "DOTENV_PRIVATE_KEY="+fixture.PrivateKey+"\n")
	values, err := dotenvx.Read()
	if err != nil {
		t.Fatal(err)
	}
	if values["HELLO"] != fixture.Plaintext {
		t.Fatal("ML-KEM fixture did not decrypt")
	}
}

func TestLoadWarnsUnlessStrictAndHonorsExec(t *testing.T) {
	useTempDirectory(t)
	clearEnv(t, "DOTENV_EXEC")
	writeFile(t, ".env", "SHA=$(echo abc)\n")

	values, err := dotenvx.Read()
	if err != nil {
		t.Fatal(err)
	}
	if values["SHA"] != "$(echo abc)" {
		t.Fatalf("SHA = %q, want literal text", values["SHA"])
	}
	if _, err := dotenvx.ReadWith(dotenvx.Options{Strict: true}); err == nil {
		t.Fatal("strict read did not fail on EXEC_DISABLED")
	}
	exec := true
	values, err = dotenvx.ReadWith(dotenvx.Options{Exec: &exec})
	if err != nil {
		t.Fatal(err)
	}
	if values["SHA"] != "abc" {
		t.Fatalf("SHA = %q, want abc", values["SHA"])
	}
	if _, err := dotenvx.ReadWith(dotenvx.Options{Strict: true}, "missing.env"); !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("strict missing file error = %v", err)
	}
	if _, err := dotenvx.Read("missing.env"); err != nil {
		t.Fatalf("non-strict missing file error = %v", err)
	}
}
