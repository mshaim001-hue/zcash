#!/bin/sh
set -eu
cases=$1
cli=$2
zair=$3
params=$4
count=0

check() {
 name=$1
 expected=$2
 rc_expected=$3
 rc=0
 actual=$("$cli" "$cases/$name.json" "$zair" "$params") || rc=$?
 case "$actual" in
  *"\"code\":\"$expected\""*) ;;
  *) echo "FAIL $name: expected $expected, got $actual"; exit 1;;
 esac
 test "$rc" -eq "$rc_expected" || { echo "FAIL $name: expected exit $rc_expected, got $rc"; exit 1; }
 count=$((count+1))
 printf '%s %s\n' "$name" "$expected"
}
check valid VERIFIED 0
check wrong-network WRONG_NETWORK 1
check wrong-pool WRONG_POOL 1
check wrong-height WRONG_HEIGHT 1
check wrong-block WRONG_SNAPSHOT 1
check wrong-commitment WRONG_SNAPSHOT 1
check wrong-nullifier-root WRONG_SNAPSHOT 1
check duplicate-note DUPLICATE_NOTE 1
check tampered-signature INVALID_SIGNATURE 1
check tampered-proof INVALID_PROOF_OR_BACKEND_ERROR 1
check missing-checkpoint WRONG_CHECKPOINT_COUNT 1
check wrong-statement WRONG_STATEMENT 1
check cross-height-replay INVALID_PROOF_OR_BACKEND_ERROR 1
check duplicate-key INVALID_BUNDLE_JSON 1
check unknown-field INVALID_BUNDLE_JSON 1
check oversized INPUT_TOO_LARGE 1
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
printf "%s" bad-params > "$tmp"
rc=0
actual=$("$cli" "$cases/valid.json" "$zair" "$tmp") || rc=$?
case "$actual" in *'"code":"PARAMS_HASH_MISMATCH"'*) ;; *) exit 1;; esac
test "$rc" -eq 2
count=$((count+1))
echo "wrong-params PARAMS_HASH_MISMATCH"
printf 'PASS %s checks\n' "$count"
