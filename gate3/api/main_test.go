package main

import (
	"context"
	"net/http/httptest"
	"strings"
	"testing"
	"testing/fstest"
)

func TestHTTPContract(t *testing.T) {
	cases := []struct {
		name, method, path, body, contentType, returned string
		code, exit                                      int
	}{
		{"verified", "POST", "/api/verify", "{}", "application/json", "\"VERIFIED\"", 200, 0},
		{"invalid", "POST", "/api/verify", "{}", "application/json", "\"WRONG_NETWORK\"", 422, 1},
		{"oversized", "POST", "/api/verify", strings.Repeat(" ", maxBundle+1), "application/json", "INPUT_TOO_LARGE", 413, 0},
		{"wrong type", "POST", "/api/verify", "{}", "text/plain", "JSON_REQUIRED", 415, 0},
		{"unknown example", "GET", "/api/examples/missing", "", "", "EXAMPLE_NOT_FOUND", 404, 0},
		{"health", "GET", "/api/health", "", "", "regtest", 200, 0},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			s := server{fstest.MapFS{}, fstest.MapFS{}, func(ctx context.Context, body []byte) ([]byte, int, error) {
				if c.exit == 0 {
					return []byte("{\"valid\":true,\"code\":\"VERIFIED\"}"), 0, nil
				}
				return []byte("{\"valid\":false,\"code\":\"WRONG_NETWORK\"}"), 1, nil
			}, make(chan struct{}, 1)}
			req := httptest.NewRequest(c.method, c.path, strings.NewReader(c.body))
			req.Header.Set("Content-Type", c.contentType)
			rec := httptest.NewRecorder()
			s.routes().ServeHTTP(rec, req)
			if rec.Code != c.code || !strings.Contains(rec.Body.String(), c.returned) {
				t.Fatalf("got %d %s", rec.Code, rec.Body.String())
			}
		})
	}
}
