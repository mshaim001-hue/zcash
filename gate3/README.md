# Gate 3: Zcash Trust demo

From the repository root:

```sh
docker compose up --build -d --wait
python3 gate3/smoke.py
```

Open **http://127.0.0.1:16085**. Select the real fixture or upload your own JSON. The page calls a Go API that executes the same pinned Rust CLI from Gate 2. The valid fixture verifies one Orchard proof at height 107 and two at 109. The six failure demos go through the same endpoint; the web app shows the server's rejection reason rather than animating a prewritten result. For a field-level test, edit the uploaded bundle or use the JSON editor. The browser does not run the cryptographic proof.

## API

- `GET /api/health` checks operational availability of the demo service after startup.
- `GET /api/examples/{id}` returns one of the public JSON fixtures.
- `POST /api/verify` accepts an `application/json` body up to 512 KiB. It returns 200 for acceptance, 422 for a rejected bundle, and a distinct error for load or timeout failures.

Only the HTTP edge is loopback-bound; the verifier runs on a closed Docker network, with no host-published port. Uploads are not persisted. The verifier runs as an unprivileged process in a read-only container with a bounded temporary filesystem. It needs no Zcash node or wallet at runtime. Building the images does fetch locked dependencies.

This proves note ownership and unspentness at two pinned checkpoints on a **local regtest** chain. It does not attest to a balance or to activity on public Testnet or mainnet. See [Gate 2](../gate2/README.md) for boundaries of the underlying proof and checkpoint trust.
