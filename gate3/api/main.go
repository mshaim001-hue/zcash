package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"io/fs"
	"log"
	"mime"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"time"
)

const maxBundle = 512 << 10

type server struct {
	static   fs.FS
	examples fs.FS
	run      func(context.Context, []byte) ([]byte, int, error)
	slots    chan struct{}
}

var exampleIDs = map[string]bool{
	"valid": true, "tampered-proof": true, "tampered-signature": true, "wrong-network": true,
	"wrong-height": true, "wrong-nullifier-root": true, "duplicate-note": true,
}

type limitedOutput struct{ bytes.Buffer }

func (b *limitedOutput) Write(p []byte) (int, error) {
	if b.Len()+len(p) > 16384 {
		return 0, errors.New("verifier output too large")
	}
	return b.Buffer.Write(p)
}

func verifier(cli, zair, params string) func(context.Context, []byte) ([]byte, int, error) {
	return func(ctx context.Context, body []byte) ([]byte, int, error) {
		ctx, cancel := context.WithTimeout(ctx, 25*time.Second)
		defer cancel()
		dir, err := os.MkdirTemp("", "zt-upload-")
		if err != nil {
			return nil, 0, err
		}
		defer os.RemoveAll(dir)
		bundle := filepath.Join(dir, "bundle.json")
		if err = os.WriteFile(bundle, body, 0600); err != nil {
			return nil, 0, err
		}
		cmd := exec.CommandContext(ctx, cli, bundle, zair, params)
		cmd.Dir = dir
		cmd.Env = []string{"PATH=/usr/bin:/bin", "TMPDIR=" + dir}
		cmd.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
		cmd.Cancel = func() error {
			err := syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL)
			if errors.Is(err, syscall.ESRCH) {
				return os.ErrProcessDone
			}
			return err
		}
		cmd.WaitDelay = 2 * time.Second
		var output limitedOutput
		cmd.Stdout = &output
		cmd.Stderr = io.Discard
		err = cmd.Run()
		if cause := ctx.Err(); cause != nil {
			return nil, 0, cause
		}
		if err == nil {
			return output.Bytes(), 0, nil
		}
		var exit *exec.ExitError
		if errors.As(err, &exit) && exit.ExitCode() == 1 {
			return output.Bytes(), 1, nil
		}
		return nil, 0, err
	}
}

func failure(w http.ResponseWriter, status int, code string) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(map[string]any{"valid": false, "code": code, "height": nil})
}

func (s server) handleVerify(w http.ResponseWriter, r *http.Request) {
	media, _, err := mime.ParseMediaType(r.Header.Get("Content-Type"))
	if err != nil || media != "application/json" || r.Header.Get("Content-Encoding") != "" {
		failure(w, 415, "JSON_REQUIRED")
		return
	}
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, maxBundle))
	if err != nil {
		var tooLarge *http.MaxBytesError
		if errors.As(err, &tooLarge) {
			failure(w, 413, "INPUT_TOO_LARGE")
		} else {
			failure(w, 400, "INPUT_IO")
		}
		return
	}
	select {
	case s.slots <- struct{}{}:
		defer func() { <-s.slots }()
	default:
		failure(w, 503, "VERIFIER_BUSY")
		return
	}
	output, exit, err := s.run(r.Context(), body)
	if err != nil {
		if errors.Is(err, context.DeadlineExceeded) {
			failure(w, 504, "VERIFIER_TIMEOUT")
		} else {
			failure(w, 503, "VERIFIER_UNAVAILABLE")
		}
		return
	}
	var result struct {
		Valid *bool
		Code  string
	}
	if json.Unmarshal(output, &result) != nil || result.Valid == nil || result.Code == "" ||
		(exit == 0) != *result.Valid || (exit == 0 && result.Code != "VERIFIED") || (exit == 1 && result.Code == "VERIFIED") {
		failure(w, 503, "VERIFIER_UNAVAILABLE")
		return
	}
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	if exit == 1 {
		w.WriteHeader(422)
	} else {
		w.WriteHeader(200)
	}
	_, _ = w.Write(output)
}

func (s server) routes() http.Handler {
	m := http.NewServeMux()
	m.HandleFunc("GET /api/health", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json; charset=utf-8")
		_, _ = io.WriteString(w, "{\"ok\":true,\"network\":\"regtest\"}\n")
	})
	m.HandleFunc("GET /api/examples/{id}", func(w http.ResponseWriter, r *http.Request) {
		id := r.PathValue("id")
		if !exampleIDs[id] {
			failure(w, 404, "EXAMPLE_NOT_FOUND")
			return
		}
		body, err := fs.ReadFile(s.examples, id+".json")
		if err != nil {
			failure(w, 503, "EXAMPLE_UNAVAILABLE")
			return
		}
		w.Header().Set("Content-Type", "application/json; charset=utf-8")
		_, _ = w.Write(body)
	})
	m.HandleFunc("POST /api/verify", s.handleVerify)
	m.HandleFunc("/api/", func(w http.ResponseWriter, r *http.Request) { failure(w, 404, "ENDPOINT_NOT_FOUND") })
	assets := http.FileServerFS(s.static)
	m.Handle("GET /{$}", assets)
	m.Handle("GET /assets/app.js", assets)
	m.Handle("GET /assets/app.css", assets)
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("X-Content-Type-Options", "nosniff")
		w.Header().Set("Referrer-Policy", "no-referrer")
		w.Header().Set("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'")
		m.ServeHTTP(w, r)
	})
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "edge" {
		serveEdge()
		return
	}
	root := "/app"
	if v := os.Getenv("ZT_ROOT"); v != "" {
		root = v
	}
	for _, p := range []string{"bin/zcash-trust-verify", "bin/zair", "data/orchard.params", "web/index.html", "data/examples/valid.json"} {
		if fi, err := os.Stat(filepath.Join(root, p)); err != nil || !fi.Mode().IsRegular() {
			log.Fatalf("Missing runtime asset: %s", p)
		}
	}
	s := server{os.DirFS(filepath.Join(root, "web")), os.DirFS(filepath.Join(root, "data", "examples")),
		verifier(filepath.Join(root, "bin", "zcash-trust-verify"), filepath.Join(root, "bin", "zair"), filepath.Join(root, "data", "orchard.params")), make(chan struct{}, 2)}
	h := &http.Server{Addr: ":8080", Handler: s.routes(), ReadHeaderTimeout: 4 * time.Second, ReadTimeout: 10 * time.Second,
		WriteTimeout: 35 * time.Second, IdleTimeout: 30 * time.Second, MaxHeaderBytes: 32 << 10}
	log.Print("Zcash Trust regtest verifier listening")
	log.Fatal(h.ListenAndServe())
}

func serveEdge() {
	target := &url.URL{Scheme: "http", Host: "verifier:8080"}
	proxy := httputil.NewSingleHostReverseProxy(target)
	proxy.Transport = &http.Transport{ResponseHeaderTimeout: 30 * time.Second, IdleConnTimeout: 30 * time.Second, MaxIdleConns: 8, MaxIdleConnsPerHost: 4, MaxConnsPerHost: 8}
	proxy.ErrorHandler = func(w http.ResponseWriter, _ *http.Request, _ error) { failure(w, 503, "VERIFIER_UNAVAILABLE") }
	handler := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == "POST" {
			if r.ContentLength > maxBundle {
				w.Header().Set("Cache-Control", "no-store")
				failure(w, 413, "INPUT_TOO_LARGE")
				return
			}
			r.Body = http.MaxBytesReader(w, r.Body, maxBundle+1)
		}
		r.Header.Del("Forwarded")
		r.Header.Del("X-Forwarded-For")
		r.Header.Del("X-Forwarded-Host")
		r.Header.Del("X-Forwarded-Proto")
		r.Host = target.Host
		proxy.ServeHTTP(w, r)
	})
	h := &http.Server{Addr: ":8080", Handler: handler, ReadHeaderTimeout: 4 * time.Second, ReadTimeout: 12 * time.Second,
		WriteTimeout: 35 * time.Second, IdleTimeout: 30 * time.Second, MaxHeaderBytes: 32 << 10}
	log.Fatal(h.ListenAndServe())
}
