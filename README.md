# Zcash Trust · Ironwood receipt verifier

A public receipt for a real Zcash Testnet transaction. An auditor or reviewer can check the native Ironwood zero-knowledge proof without obtaining a wallet seed, viewing key, or unrelated payment history.

**Category:** Records & Verification · Zcash Build Weekend Kazakhstan.  
**Team:** Maxat Shaimardinov (project owner and reviewer); ChatGPT (AI-assisted implementation, testing, and demo production).

## Run

Use Docker and an internet connection. The app listens locally:

```sh
docker build -t zcash-trust .
docker run --rm -p 127.0.0.1:8080:8080 zcash-trust
```

Open http://127.0.0.1:8080. Click **Run real Testnet example** and then **Test the wrong block**.

- The real transaction is accepted at block **4,761,526**. It has **2 Ironwood actions**.
- The same transaction with block **4,761,527** is rejected.
- An invalid transaction ID is rejected before any network call.
- When the sources disagree or cannot corroborate the claim, the app reports **inconclusive**, not verified.

Run the three live API checks with `python3 scripts/smoke.py`. The Docker build runs four Rust unit tests with the committed Cargo lockfile.

## What is checked

1. The app fetches a *public* transaction from two TLS lightwalletd endpoints; both must report the same mined height and serialized transaction bytes.
2. Both endpoints must return the matching Testnet block hash and compact transaction listing.
3. The official Rust Zcash library decodes the transaction and recomputes the transaction ID. The pinned Orchard library independently verifies the native Ironwood Halo2 bundle proof on the app's machine. The app does not return a positive result unless all of those checks succeed.

No wallet secrets or viewing keys are required. The app sends the public transaction ID to the endpoints you can see in the result. This demo does not track private addresses, amounts, or balances.

## Limits

- It is not a proof of reserves, proof of sender identity, proof of the precise payment amount or recipient, or proof of all funds held over a period.
- Chain inclusion is corroborated by configured endpoints, not an independently maintained local full-node consensus state. The native proof check does not itself re-validate the chain, reorg finality, or all transaction signatures and consensus rules.
- This demo supports **Testnet only**; there is no send, wallet connection, mainnet mode, or production service. Endpoint availability may vary.
- The first run also builds the public verification key. Concurrent proof checks are limited to one; a busy verifier asks the caller to retry.
- The public demo fixture is a transaction ID and block height, not a precomputed verification result. The two cases use the live API.

## Provenance and demo

The project plan and empty GitHub repository predated this implementation. During the Build Weekend we tested ZAIR against Orchard, found the fresh faucet note was in Ironwood after NU6.3, and built the receipt verifier for that actual Testnet transaction. See [Gate 1 findings](docs/gate1-testnet.md). No ZAIR or Orchard cryptographic code was altered.

Major AI assistance: scaffolding, API/UI code, QA, orchestration, documentation, and English demo narration. The demo is a live screen capture of the same DeskDive desktop, not a mock-up. No spending key or live wallet view appears in it.

Dependencies retain their upstream licenses. Sources: [ZIP 258](https://zips.z.cash/zip-0258), [ZIP 229](https://zips.z.cash/zip-0229), [lightwallet protocol](https://github.com/zcash/lightwallet-protocol), [librustzcash](https://github.com/zcash/librustzcash), and [Orchard](https://github.com/zcash/orchard).

Submitted commit and Telegram video URL should be entered at [the official submission form](https://buildz.cash/submit) by the project owner. This repository has not been submitted automatically.

