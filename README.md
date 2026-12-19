# Zcash Trust: Proof of Financial Discipline

## 1. Team

- **Maxat Shaimardinov** — project lead and hackathon participant.
- **AI assistance:** Luna and Lumi helped with implementation, coordination and testing. The approved project scope and submission decisions remain with the project lead.

## 2. Project Description

A team can give a reviewer cryptographic evidence that it controlled unspent shielded notes at specified checkpoints, without publishing its wallet or balances. The reviewer opens a known bundle or uploads JSON. This demo accepts the published Orchard checkpoints at local block heights **107** and **109** and explains why incorrect bundles fail.

## 3. Zcash Integration

- A private, pre-NU6.3 Zcash regtest chain produced real Orchard transactions. [ZAIR](https://github.com/equilibriumco/zair) generated Halo2 proofs of ownership and unspentness and signed the application checkpoint messages. The Rust CLI verifies both with ZAIR, while a Go API and React/TypeScript interface expose the results.
- The seed, wallet and witness stay with the prover. A reviewer needs only the signed bundle and published checkpoint data. Public fields include roots, heights, value commitments and a domain-specific note identifier, so repeated presentations can be linkable within the demo domain.
- The demo uses **local regtest, not public Testnet or mainnet**. Public Testnet restricts new Orchard deposits after NU6.3 and new Sapling deposits after NU8. The selected ZAIR version has no Ironwood support. See [the Gate 1 notes](regtest/README.md).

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

The original bundle passes with **one** verified note at height 107 and **two** at 109. Altered proof or signature, wrong network, height or snapshot, and duplicate notes are rejected by the same backend. See [Gate 2](gate2/README.md) for the standalone CLI and tests.

## 7. Project Limitations

The demo proves ownership and unspentness of the demonstrated notes at specific local checkpoints. It does not prove a balance threshold, continuous financial history, liabilities, or a public-network balance. The verifier pins the published roots and does not replay the chain independently. ZAIR is unaudited. This is a local hackathon demo, not a production service.
