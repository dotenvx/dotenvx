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

func TestConfiguredFileSelection(t *testing.T) {
	methods := []struct {
		name      string
		call      func(...string) (map[string]string, error)
		laterWins bool
		injects   bool
	}{
		{"Load", func(files ...string) (map[string]string, error) {
			err := dotenvx.Load(files...)
			return map[string]string{"DOTENVX_GO_TEST_SELECTED": os.Getenv("DOTENVX_GO_TEST_SELECTED")}, err
		}, false, true},
		{"Overload", func(files ...string) (map[string]string, error) {
			err := dotenvx.Overload(files...)
			return map[string]string{"DOTENVX_GO_TEST_SELECTED": os.Getenv("DOTENVX_GO_TEST_SELECTED")}, err
		}, true, true},
		{"Read", dotenvx.Read, true, false},
	}
	cases := []struct {
		name      string
		env       map[string]string
		files     []string
		want      string
		wantLater string
	}{
		{name: "default", want: "default"},
		{name: "DOTENV_FILE", env: map[string]string{"DOTENV_FILE": "first.env"}, want: "first"},
		{name: "DOTENV_PATH", env: map[string]string{"DOTENV_PATH": "second.env"}, want: "second"},
		{name: "file wins over path", env: map[string]string{"DOTENV_FILE": "first.env", "DOTENV_PATH": "second.env"}, want: "first"},
		{name: "empty file falls back to path", env: map[string]string{"DOTENV_FILE": "", "DOTENV_PATH": "second.env"}, want: "second"},
		{name: "explicit file wins", env: map[string]string{"DOTENV_FILE": "missing.env", "DOTENV_PATH": "also-missing.env"}, files: []string{"first.env"}, want: "first"},
		{name: "multiple configured files", env: map[string]string{"DOTENV_FILE": " first.env, second.env "}, want: "first", wantLater: "second"},
		{name: "explicit files keep order", env: map[string]string{"DOTENV_FILE": "missing.env"}, files: []string{"first.env", "second.env"}, want: "first", wantLater: "second"},
		{name: "production key inference", env: map[string]string{"DOTENV_PRIVATE_KEY_PRODUCTION": strings.Repeat("1", 64)}, want: "production"},
		{name: "configured file wins over inference", env: map[string]string{"DOTENV_FILE": "first.env", "DOTENV_PRIVATE_KEY_PRODUCTION": strings.Repeat("1", 64)}, want: "first"},
	}
	for _, method := range methods {
		t.Run(method.name, func(t *testing.T) {
			for _, tc := range cases {
				t.Run(tc.name, func(t *testing.T) {
					useTempDirectory(t)
					clearEnv(t, "DOTENVX_GO_TEST_SELECTED")
					for file, value := range map[string]string{".env": "default", "first.env": "first", "second.env": "second", ".env.production": "production"} {
						writeFile(t, file, "DOTENVX_GO_TEST_SELECTED="+value+"\n")
					}
					for key, value := range tc.env {
						t.Setenv(key, value)
					}
					values, err := method.call(tc.files...)
					if err != nil {
						t.Fatal(err)
					}
					want := tc.want
					if method.laterWins && tc.wantLater != "" {
						want = tc.wantLater
					}
					if got := values["DOTENVX_GO_TEST_SELECTED"]; got != want {
						t.Fatalf("selected value = %q, want %q", got, want)
					}
					if !method.injects {
						if _, ok := os.LookupEnv("DOTENVX_GO_TEST_SELECTED"); ok {
							t.Fatal("Read modified the process environment")
						}
					}
				})
			}
			t.Run("missing configured file does not fall back", func(t *testing.T) {
				useTempDirectory(t)
				writeFile(t, ".env", "DOTENVX_GO_TEST_SELECTED=default\n")
				clearEnv(t, "DOTENVX_GO_TEST_SELECTED")
				t.Setenv("DOTENV_FILE", "missing.env")
				_, err := method.call()
				if !errors.Is(err, fs.ErrNotExist) {
					t.Fatalf("got %v, want missing-file error", err)
				}
				if _, ok := os.LookupEnv("DOTENVX_GO_TEST_SELECTED"); ok {
					t.Fatal("injected values despite missing configured file")
				}
			})
		})
	}
}

func TestFilePrecedence(t *testing.T) {
	useTempDirectory(t)
	writeFile(t, ".env.first", "DOTENVX_GO_TEST_EXISTING=first\nDOTENVX_GO_TEST_ORDER=first\n")
	writeFile(t, ".env.second", "DOTENVX_GO_TEST_EXISTING=second\nDOTENVX_GO_TEST_ORDER=second\n")
	t.Setenv("DOTENVX_GO_TEST_EXISTING", "process")
	clearEnv(t, "DOTENVX_GO_TEST_ORDER")

	if err := dotenvx.Load(".env.first", ".env.second"); err != nil {
		t.Fatal(err)
	}
	assertEnv(t, "DOTENVX_GO_TEST_EXISTING", "process")
	assertEnv(t, "DOTENVX_GO_TEST_ORDER", "first")

	values, err := dotenvx.Read(".env.first", ".env.second")
	if err != nil {
		t.Fatal(err)
	}
	if len(values) != 2 || values["DOTENVX_GO_TEST_EXISTING"] != "second" || values["DOTENVX_GO_TEST_ORDER"] != "second" {
		t.Fatalf("Read returned %v, want both values from the second file", values)
	}
	assertEnv(t, "DOTENVX_GO_TEST_EXISTING", "process")
	assertEnv(t, "DOTENVX_GO_TEST_ORDER", "first")

	if err := dotenvx.Overload(".env.first", ".env.second"); err != nil {
		t.Fatal(err)
	}
	assertEnv(t, "DOTENVX_GO_TEST_EXISTING", "second")
	assertEnv(t, "DOTENVX_GO_TEST_ORDER", "second")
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

func TestMissingFileDoesNotInjectPartialResults(t *testing.T) {
	useTempDirectory(t)
	clearEnv(t, "DOTENVX_GO_TEST_HELLO")
	writeFile(t, ".env", "DOTENVX_GO_TEST_HELLO=World\n")

	err := dotenvx.Load(".env", ".env.missing")
	var pathError *fs.PathError
	if !errors.Is(err, fs.ErrNotExist) || !errors.As(err, &pathError) || pathError.Path != ".env.missing" {
		t.Fatalf("Load returned %v, want a path error for .env.missing", err)
	}
	if _, exists := os.LookupEnv("DOTENVX_GO_TEST_HELLO"); exists {
		t.Fatal("Load modified the environment despite returning an error")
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
