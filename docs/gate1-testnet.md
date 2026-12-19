# Historical investigation: Zcash Testnet compatibility

> Archived exploration, not the submission path. For the working proof of ownership and unspentness, see [Orchard regtest](../regtest/README.md) and the [web demo](../gate3/README.md).

19 December 2026. ZAIR upstream commit: `902d1a01009e9ccd3b70eba8b78bb5ef7d64f7e9`.

## Verified

- ZAIR built in Docker on an Apple Silicon Mac with Rust 1.85.1 and protoc 3.21.12; `zair --help` ran successfully. The Linux x86-64 cloud build also succeeded.
- The Orchard-only public snapshot smoke test passed at testnet height 1,842,430.
- A public testnet snapshot at height 4,761,526 built in about 211 seconds. The block hash and serialized Orchard tree matched between `testnet.zec.rocks:443` and `testnet.fastz.cash:443`. The full nullifier-gap root was derived from one endpoint, not independently reconstructed.
- A new testnet-only account received an independently confirmed Valar faucet transaction at 4,761,526. Two providers reported **0 Orchard actions and 2 Ironwood actions** for that transaction. An earlier faucet receipt could not be corroborated by the providers checked.
- The pinned ZAIR Orchard scan found **zero eligible notes** and correctly produced **no signed proof**. The offline acceptance/rejection tests were therefore not run.

## Reproduce the public smoke test

From the pinned ZAIR checkout, with Rust 1.85.1 and `protoc` installed:

```sh
cargo +1.85.1 build --locked --release -p zair-cli
ZAIR="$PWD/target/release/zair"
mkdir -p /tmp/zcash-trust-orchard-smoke
cd /tmp/zcash-trust-orchard-smoke
"$ZAIR" config build --network testnet --pool orchard \
  --height 1842430 --lightwalletd https://testnet.zec.rocks:443
```

Expected: `config.json`, `snapshot-orchard.bin`, `gaptree-orchard.bin`. These are snapshot inputs, not a proof.

## What blocks the original approach

[ZIP 258](https://zips.z.cash/zip-0258) directs newly shielded value to Ironwood after NU6.3. The tested ZAIR version supports Orchard and Sapling, not the Ironwood value pool. A different faucet alone will not make a fresh deposit become an Orchard note.

A public Testnet Orchard demo at historical heights would require a suitable note controlled by the prover. The project instead uses an isolated Orchard regtest chain for the implemented proof flow.

No real funds, credentials, spending keys, viewing keys, seed, address, transaction identifiers or private artifacts are included. No upstream proof code was modified. AI assisted with the isolated run and documentation.
