"""Black-box checks through the Go HTTP server and real offline verifier."""
import json
import sys
import urllib.error
import urllib.request

base = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:16085"
def call(path, payload=None, media="application/json"):
    req = urllib.request.Request(base + path, data=payload)
    if payload is not None:
        req.add_header("Content-Type", media)
    try:
        resp = urllib.request.urlopen(req, timeout=32)
    except urllib.error.HTTPError as err:
        resp = err
    with resp:
        return resp.status, resp.headers, resp.read()

def example(name):
    status, _, data = call("/api/examples/" + name)
    assert status == 200, (name, status)
    return data

def verify(data, status, code, media="application/json"):
    actual, headers, result = call("/api/verify", data, media)
    obj = json.loads(result)
    assert actual == status and obj["code"] == code and obj["valid"] is (status == 200), (actual, obj)
    assert headers["Cache-Control"] == "no-store"
    return obj

health, _, payload = call("/api/health")
assert health == 200 and json.loads(payload)["network"] == "regtest"
page, headers, html = call("/")
assert page == 200 and b"/assets/app.js" in html and "connect-src 'self'" in headers["Content-Security-Policy"]
assert call("/assets/app.js")[0] == 200 and call("/assets/app.css")[0] == 200
assert call("/api/examples/unknown")[0] == 404
valid = example("valid")
result = verify(valid, 200, "VERIFIED")
assert [(c["height"], c["verified_notes"]) for c in result["checkpoints"]] == [(107, 1), (109, 2)]
print("Valid package: 107 => 1, 109 => 2")
known = {
    "tampered-proof": "INVALID_PROOF_OR_BACKEND_ERROR",
    "tampered-signature": "INVALID_SIGNATURE",
    "wrong-network": "WRONG_NETWORK", "wrong-height": "WRONG_HEIGHT",
    "wrong-nullifier-root": "WRONG_SNAPSHOT", "duplicate-note": "DUPLICATE_NOTE",
}
for name, code in known.items():
    verify(example(name), 422, code)
    print(name, code)
mutated = json.loads(valid)
mutated["checkpoints"][1]["block_hash"] = "0" * 64
verify(json.dumps(mutated).encode(), 422, "WRONG_SNAPSHOT")
verify(valid, 415, "JSON_REQUIRED", "text/plain")
verify(b" " * (512 * 1024 + 1), 413, "INPUT_TOO_LARGE")
print("PASS: live Go route, website assets, real verification, upload contract, and all example rejections")
