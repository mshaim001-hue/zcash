#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")"
image=debian:bookworm-slim
target=zcash-trust-regtest-target
public=zcash-trust-regtest-public
private=zcash-trust-regtest_private
zair=/target/release/zair
printf 'Checkpoints and block proofs for local regtest\n'
rpc() { docker compose exec -T zcashd zcash-cli -conf=/tmp/zcash.conf -datadir=/state "$@"; }
test "$(rpc getconnectioncount)" = 0
rpc getblockchaininfo | grep -q '"chain": "regtest"'
snapshot_list=$(docker compose exec -T zcashd sh -c 'cat /private/snapshot-a; if [ -s /private/snapshot-b ]; then cat /private/snapshot-b; fi')
start=$(/bin/date +%s)
docker run --rm --network zcash-trust-regtest_default -e RUST_LOG=info -e RAYON_NUM_THREADS=4 -v "$target:/target:ro" -v "$private:/private" -v "$public:/public" "$image" sh -eu -c '
umask 077
cd /private
test -s mnemonic
if [ ! -s seed.hex ]; then
 /target/release/zair key derive-seed --mnemonic-file mnemonic --no-passphrase --output seed.hex
fi
if [ ! -s /public/orchard.params ]; then
 /target/release/zair setup orchard --params-out /public/orchard.params
fi
'
for height in $snapshot_list; do
    hash=$(rpc getblockhash "$height")
    root=$(rpc z_gettreestate "$height" | python3 -c 'import json,sys; print(json.load(sys.stdin)["orchard"]["commitments"]["finalRoot"])')
    docker run --rm --network zcash-trust-regtest_default -e RUST_LOG=info -e RAYON_NUM_THREADS=4 -e "HEIGHT=$height" -e "HASH=$hash" -e "ROOT=$root" -v "$target:/target:ro" -v "$private:/private" -v "$public:/public" "$image" sh -eu -c '
    umask 077
    mkdir -p "/public/$HEIGHT" "/private/proof-$HEIGHT"
    cd "/private/proof-$HEIGHT"
    p="/public/$HEIGHT"
    zair=/target/release/zair
    "$zair" config build --network regtest --pool orchard --target-orchard ZCASH-TRUST-REGTEST-V1 --lightwalletd http://lightwalletd:9067 --height "$HEIGHT" --config-out "$p/config.json" > snapshot.log 2>&1 || { tail -25 snapshot.log; exit 1; }
    expected=$(printf "%s" "$ROOT" | sed "s/^0x//")
    target_root=$(grep note_commitment_root "$p/config.json" | cut -d: -f2 | tr -cd 0-9a-f)
    test -n "$expected" && test "$target_root" = "$expected" || { printf "Node/config commitment root mismatch: node %s; config %s\n" "$expected" "$target_root"; exit 1; }
    printf "zcash-trust:v1\nnetwork=regtest\npool=orchard\nheight=%s\nblock_hash=%s\ncommitment_root=%s\n" "$HEIGHT" "$HASH" "$expected" > "$p/message.txt"
    echo "Snapshot $HEIGHT: commitment root matches the local node."
    "$zair" claim run --lightwalletd http://lightwalletd:9067 --config "$p/config.json" --birthday 105 --seed /private/seed.hex --message "$p/message.txt" --orchard-params /public/orchard.params --submission-out "$p/submission.json" > prove.log 2>&1 || { grep -E "Error|No proofs|Scan complete|failed" prove.log | tail -12; exit 1; }
    test -s "$p/submission.json"
    echo "Proof and signature written for snapshot $HEIGHT."
    '
    docker run --rm --network none -e "HEIGHT=$height" -e RAYON_NUM_THREADS=4 -v "$target:/target:ro" -v "$public:/public:ro" "$image" sh -eu -c '
    cd "/public/$HEIGHT"
    /target/release/zair verify run --config config.json --message message.txt --submission-in submission.json --orchard-params /public/orchard.params
    '
done
echo "Elapsed seconds: $(($(date +%s) - start))"
