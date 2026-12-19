# Zcash Trust: Proof of Financial Discipline

**Category:** Records & Verification  
**Project license:** [MIT](LICENSE)

## 1. Team

- **Maxat Shaimardinov** — project lead and hackathon participant.
- **AI assistance:** Luna and Lumi helped with implementation, coordination and testing. The approved project scope and submission decisions remain with the project lead.

## 2. Project Description

A team can give a reviewer cryptographic evidence that it controlled unspent shielded notes at specified checkpoints, without publishing its wallet or balances. The reviewer opens a known bundle or uploads JSON. This demo accepts the published Orchard checkpoints at local block heights **107** and **109** and explains why incorrect bundles fail.

## 3. Zcash Integration

- A private, pre-NU6.3 Zcash regtest chain produced real Orchard transactions. [ZAIR](https://github.com/equilibriumco/zair) generated Halo2 proofs of ownership and unspentness and signed the application checkpoint messages. The Rust CLI verifies both with ZAIR, while a Go API and React/TypeScript interface expose the results.
- The seed, wallet and witness stay with the prover. A reviewer needs only the signed bundle and published checkpoint data. Public fields include roots, heights, value commitments and a domain-specific note identifier, so repeated presentations can be linkable within the demo domain.
- The demo uses **local regtest, not public Testnet or mainnet**. Public Testnet restricts new Orchard deposits after NU6.3 and new Sapling deposits after NU8. The selected ZAIR version has no Ironwood support. See [the Gate 1 notes](regtest/README.md).

**Trust boundary.** Zcash defines Orchard notes, commitments and nullifiers on the chain. ZAIR's application-specific Halo2 proof checks that a note exists and is unspent relative to the supplied checkpoint roots; its authorization signature binds the proof to the application checkpoint message. Zcash consensus does not endorse this application proof or the demo's balance. The application pins the published block hashes, commitment roots and nullifier-gap roots. An offline reviewer must trust that those published roots describe the intended chain state: the verifier does not revalidate or replay the chain.

## 4. Installation

- Prerequisites: Docker Engine/Desktop with Compose v2. Python 3 is optional for HTTP smoke tests. First build downloads locked dependencies.
- Clone the repository and run the command below from its root. No wallet, faucet, seed, API key or public node is needed to verify the supplied bundle.

## 5. Running the Project

```sh
docker compose up --build -d --wait
```

Open **http://127.0.0.1:16085**. The loopback HTTP edge is the only exposed container; the proof verifier is on a closed Docker network. Select **Verify bundle**, choose a test case, or upload a JSON file. The app does not persist uploads.

## 6. Testing

```sh
python3 gate3/smoke.py
```

The original bundle passes with **one** verified note at height 107 and **two** at 109. Altered proof or signature, wrong network, height or snapshot, and duplicate notes are rejected by the same backend. The application was rebuilt without Docker build cache and passed the HTTP smoke suite in a new Compose project. Proof generation was also repeated on a fresh local chain with empty volumes. See [Gate 2](gate2/README.md) for the standalone CLI and tests.

## 7. Project Limitations

The demo proves ownership and unspentness of the demonstrated notes at specific local checkpoints. It does not prove a balance threshold, continuous financial history, liabilities, or a public-network balance. The verifier pins the published roots and does not replay the chain independently. ZAIR is unaudited. This is a local hackathon demo, not a production service.

## 8. Prior Work & Reused Code / Licenses

The pre-existing work was the upstream Zcash, ZAIR and application-tooling code listed below. The hackathon work in this repository added the ZAIR regtest network integration, generated the two local checkpoints and proofs, built the standalone Rust verifier, wrote the Go API and React UI, and exercised the positive and negative cases. The separate Ironwood receipt experiment is not part of this version.

| Component | How it is used | Upstream license |
| --- | --- | --- |
| [ZAIR, pinned commit](https://github.com/equilibriumco/zair/tree/902d1a01009e9ccd3b70eba8b78bb5ef7d64f7e9) | Existing proof generation and verification. Our patch adds explicit regtest support; it does not change the proof circuit. | MIT, © 2025 Eiger Oy. [Preserved upstream notice](licenses/ZAIR-MIT.txt). |
| [zcashd v5.9.0](https://github.com/zcash/zcash/blob/v5.9.0/COPYING) | Unmodified historical Docker image used only in the isolated pre-NU6.3 proving chain. | MIT, with [additional upstream notices](licenses/ZCASH-COPYING.txt). |
| [lightwalletd v0.4.18](https://github.com/zcash/lightwalletd/blob/v0.4.18/LICENSE) | Serves the local blocks and trees needed during proof generation. | MIT, © 2019 Electric Coin Company ([notice](licenses/LIGHTWALLETD-MIT.txt)). |
| [React and React DOM v19.2.4](https://github.com/facebook/react/blob/v19.2.4/LICENSE) | Client UI and rendering. | MIT, © Meta Platforms, Inc. and affiliates ([notice](licenses/REACT-MIT.txt)). |
| [Go standard library](https://go.dev/LICENSE) | HTTP server, loopback proxy and process integration. | BSD-3-Clause, © The Go Authors ([notice](licenses/GO-BSD-3-Clause.txt)). |

The MIT license at the repository root covers the project’s own contributions. Third-party packages keep their upstream licenses and notices.

## 9. Submitted Version

- Repository: https://github.com/mshaim001-hue/zcash
- Status: **not submitted**. Once the release is approved and merged, record the exact 40-character commit with `git rev-parse main` and use that immutable commit in the submission form. Do not treat this preparation branch as the submitted version.
- Demo video: pending final recording and publication. Add the public video link here when available.
