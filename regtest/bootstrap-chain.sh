#!/bin/sh
set -eu
cd "$(dirname "$0")"
docker compose create zcashd
docker run --rm --network none -v zcash-trust-regtest_chain:/state -v zcash-trust-regtest_private:/private \
 debian:bookworm-slim sh -ec 'chown 2001:2001 /state /private; chmod 700 /state /private'
docker compose up -d --wait zcashd
docker compose exec -T zcashd sh -eu -c '
umask 077
rpc() { zcash-cli -conf=/tmp/zcash.conf -datadir=/state "$@"; }
rpc getblockchaininfo | grep -q "\"chain\": \"regtest\""
test "$(rpc getconnectioncount)" = 0
if [ ! -s /private/mnemonic ]; then
 rpc z_exportwallet zcashtrustdisposableregtestexport >/dev/null
 grep recovery_phrase= /private/zcashtrustdisposableregtestexport | cut -d "\"" -f2 > /private/mnemonic
 test -s /private/mnemonic
 rm /private/zcashtrustdisposableregtestexport
fi
rpc -stdin walletconfirmbackup </private/mnemonic >/dev/null 2>&1
if [ "$(rpc getblockcount)" -lt 105 ]; then rpc generate 105 >/dev/null; fi
if [ ! -s /private/receiver ]; then
 account=$(rpc z_getnewaccount | grep "\"account\"" | tr -cd 0-9)
 test "$account" = 0
 rpc z_getaddressforaccount 0 "[\"orchard\"]" | grep "\"address\"" | cut -d "\"" -f4 >/private/receiver
 test -s /private/receiver
fi
operation_status() {
  rpc z_getoperationstatus "[\"$(cat "$1")\"]" | grep "\"status\"" | cut -d "\"" -f4
}
opwait() {
  for n in $(seq 1 90); do
    status=$(operation_status "$1")
    case "$status" in success) return 0;; failed|cancelled) echo "Orchard operation $status"; return 1;; esac
    sleep 2
  done
  echo "Orchard operation timed out"; return 1
}
if [ ! -s /private/snapshot-a ]; then
 if [ ! -s /private/shield-op ]; then
  rpc z_shieldcoinbase "*" "$(cat /private/receiver)" null 1 | grep "\"opid\"" | cut -d "\"" -f4 >/private/shield-op
 fi
 opwait /private/shield-op
 rpc generate 2 >/dev/null
 rpc getblockcount >/private/snapshot-a
fi
if [ ! -s /private/snapshot-b ]; then
 # Mining can return before the wallet has processed the shielded receipt.
 ready=0
 for n in $(seq 1 30); do
   if rpc z_getbalanceforaccount 0 1 | grep -q "\"orchard\""; then ready=1; break; fi
   sleep 1
 done
 test "$ready" = 1 || { echo "Wallet has not observed confirmed Orchard funding"; exit 1; }
 if [ -s /private/internal-op ]; then
   case "$(operation_status /private/internal-op)" in
     failed|cancelled) rm /private/internal-op;;
   esac
 fi
 if [ ! -s /private/internal-op ]; then
  dest=$(rpc z_getaddressforaccount 0 "[\"orchard\"]" 17 | grep "\"address\"" | cut -d "\"" -f4)
  rpc z_sendmany "$(cat /private/receiver)" "[{\"address\":\"$dest\",\"amount\":1}]" 1 null FullPrivacy >/private/internal-op
 fi
 opwait /private/internal-op
 rpc generate 2 >/dev/null
 rpc getblockcount >/private/snapshot-b
fi
printf "Local checkpoints: "
tr "\\n" " " </private/snapshot-a
cat /private/snapshot-b
'
docker compose up -d lightwalletd
