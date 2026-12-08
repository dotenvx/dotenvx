// Package dotenvx loads plaintext and encrypted dotenv files using the shared
// dotenvx SDK.
package dotenvx

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"strings"
)

type source struct {
	Type  string `json:"type"`
	Value string `json:"value"`
}

type loadOptions struct {
	Cwd               string            `json:"cwd"`
	Sources           []source          `json:"sources"`
	ProcessEnv        map[string]string `json:"process_env"`
	Overload          bool              `json:"overload"`
	Strict            bool              `json:"strict"`
	ResolveReferences bool              `json:"resolve_references"`
	Exec              *bool             `json:"exec,omitempty"`
	Expand            *bool             `json:"expand,omitempty"`
}

// Options configures LoadWith, OverloadWith, and ReadWith. The zero value
// matches Load, Overload, and Read.
type Options struct {
	// Strict returns an error on any loading problem, instead of printing it
	// to stderr and continuing. Dotenv.toml strict = true does the same.
	Strict bool
	// Exec runs $(...) command substitution. Nil defers to DOTENV_EXEC, then
	// Dotenv.toml exec, and is off by default.
	Exec *bool
	// Expand expands ${VAR} references. Nil defers to DOTENV_EXPAND, then
	// Dotenv.toml expand, and is on by default.
	Expand *bool
}

type diagnostic struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	Path    string `json:"path"`
	Strict  bool   `json:"strict"`
}

type loadResult struct {
	Values      map[string]string `json:"values"`
	Injected    map[string]string `json:"injected"`
	Diagnostics []diagnostic      `json:"diagnostics"`
	Summary     string            `json:"summary"`
	Error       string            `json:"error"`
}

// Load loads dotenv files into the process environment. Explicit files take
// precedence over DOTENV_FILE and DOTENV_PATH. With no file selection, the shared
// SDK infers files from exported private-key names, falling back to .env.
// Existing environment variables and earlier files take precedence.
func Load(files ...string) error {
	return inject(files, false, Options{})
}

// LoadWith is Load with Options.
func LoadWith(options Options, files ...string) error {
	return inject(files, false, options)
}

// Overload loads dotenv files into the process environment, replacing existing
// values. Later files take precedence.
func Overload(files ...string) error {
	return inject(files, true, Options{})
}

// OverloadWith is Overload with Options.
func OverloadWith(options Options, files ...string) error {
	return inject(files, true, options)
}

// Read returns the values from dotenv files without changing the process
// environment. Later files take precedence.
func Read(files ...string) (map[string]string, error) {
	return ReadWith(Options{}, files...)
}

// ReadWith is Read with Options.
func ReadWith(options Options, files ...string) (map[string]string, error) {
	result, err := load(files, true, options)
	if err != nil {
		return nil, err
	}
	return result.Values, nil
}

func inject(files []string, overload bool, options Options) error {
	result, err := load(files, overload, options)
	if err != nil {
		return err
	}

	for key, value := range result.Injected {
		if err := os.Setenv(key, value); err != nil {
			return fmt.Errorf("dotenvx: setting %q: %w", key, err)
		}
	}
	if result.Summary != "" {
		fmt.Fprintln(os.Stderr, result.Summary)
	}
	return nil
}

func load(files []string, overload bool, options Options) (loadResult, error) {
	cwd, err := os.Getwd()
	if err != nil {
		return loadResult{}, err
	}
	sources := make([]source, 0, len(files))
	for _, file := range files {
		sources = append(sources, source{Type: "file", Value: file})
	}
	env := make(map[string]string)
	for _, entry := range os.Environ() {
		key, value, ok := strings.Cut(entry, "=")
		if ok {
			env[key] = value
		}
	}

	result, err := loadNative(loadOptions{
		Cwd:               cwd,
		Sources:           sources,
		ProcessEnv:        env,
		Overload:          overload,
		Strict:            options.Strict,
		ResolveReferences: true,
		Exec:              options.Exec,
		Expand:            options.Expand,
	})
	if err != nil {
		return result, err
	}
	for _, diagnostic := range result.Diagnostics {
		if diagnostic.Strict {
			return result, diagnosticError(diagnostic)
		}
	}
	for _, diagnostic := range result.Diagnostics {
		mark := "☠"
		if diagnostic.Code == "EXEC_DISABLED" {
			mark = "⚠"
		}
		fmt.Fprintln(os.Stderr, mark, diagnostic.Message)
	}
	return result, nil
}

func diagnosticError(diagnostic diagnostic) error {
	switch diagnostic.Code {
	case "MISSING_ENV_FILE":
		return &fs.PathError{Op: "open", Path: diagnostic.Path, Err: fs.ErrNotExist}
	case "EACCES":
		return &fs.PathError{Op: "open", Path: diagnostic.Path, Err: fs.ErrPermission}
	default:
		return errors.New(diagnostic.Message)
	}
}
