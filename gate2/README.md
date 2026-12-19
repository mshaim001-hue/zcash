# Gate 2: standalone Orchard proof verifier

Zcash Trust verifies **ownership and unspentness, checkpoint by checkpoint**. The MVP does not prove a sum or threshold, a continuous balance, owner identity across heights, or reserves versus liabilities. The fixtures come from our isolated, pre-NU6.3 **regtest**, not the public Zcash network.

## Run

With Docker and the pinned ZAIR backend built once using `sh regtest/build.sh`:

```sh
sh gate2/run-offline.sh
sh gate2/run-offline.sh --test
sh gate2/run-offline.sh path/to/my-bundle.json
```

There is no need to start a node or fund a wallet to verify these fixtures. The build phase can fetch locked dependencies; the actual verification containers have no network, wallet, seed, viewing keys, or witness mounts. The CLI pins the expected deterministic Orchard parameters by SHA-256. Give it a trusted build of the ZAIR executable, not a file supplied by an uploader. The direct CLI signature is `zcash-trust-verify BUNDLE_JSON ZAIR_BINARY ORCHARD_PARAMS`.

## What the CLI verifies

1. Strict bounded JSON decoding, with exact network, pool, version and claim. The expected height order is 107 then 109.
2. Each block hash, commitment root and nullifier-gap root agree with the trusted checkpoint files embedded at build time. The package cannot choose its own trusted roots. An offline verifier does not revalidate the underlying chain history; it relies on that published checkpoint data.
3. At least one Orchard proof per checkpoint, no Sapling proofs, canonical field sizes, and no duplicate ZAIR note identifier **within a checkpoint**. The same note can legitimately exist at more than one height; the domain-specific public note identifier may link such appearances. Never add notes from different heights together.
4. Separate verification of Halo2 proofs against the pinned roots and ZAIR spend authorization signatures over the pinned application message. We use ZAIR's existing proof and signature verification; this is a separate application verifier, not an independent implementation of Halo2. ZAIR is unaudited.

The CLI writes one JSON result. Exit codes: **0** verified, **1** rejected package, **2** operational/configuration error. Proof-engine errors are fail-closed and never reported as success. The basic negative suite covers bad proof and signature, wrong pool/network/height/block hash/roots, duplicated note or keys, cross-height replay, oversized bundle and modified public parameters. Verification for an uploaded bundle is with respect to the same embedded published checkpoints.

Next: add a Go API using this exit-code/JSON contract and a React interface for the valid fixture, uploaded JSON, and rejection demos.
