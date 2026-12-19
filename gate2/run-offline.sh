#!/bin/sh
# From a repository checkout with the pinned ZAIR backend built by regtest/build.sh.
set -eu
base=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
mode=$base/gate2/fixtures/valid.json
test $# -le 1
if [ $# -eq 1 ]; then mode=$1; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
mkdir -p "$work/gate2" "$work/regtest/fixtures/107" "$work/regtest/fixtures/109"
cp "$base/gate2/Cargo.toml" "$base/gate2/Cargo.lock" "$work/gate2/"
cp -R "$base/gate2/src" "$base/gate2/tests" "$work/gate2/"
for h in 107 109; do
    cp "$base/regtest/fixtures/$h/config.json" "$base/regtest/fixtures/$h/message.txt" "$work/regtest/fixtures/$h/"
done
if [ "$mode" = --test ]; then
 python3 "$base/gate2/tests/generate_cases.py" "$base/gate2/fixtures/valid.json" "$work/gate2/cases"
fi
tar -C "$work" -cf - gate2 regtest |
 docker run --rm -i --network none -v zcash-trust-gate2-src:/src debian:bookworm-slim tar -xf - -C /src
docker run --rm -v zcash-trust-gate2-src:/src -v zcash-trust-regtest-cargo:/usr/local/cargo/registry \
 -v zcash-trust-gate2-target:/target -e CARGO_TARGET_DIR=/target -w /src/gate2 \
 rust:1.85.1-bookworm cargo build --locked --release
docker run --rm --network none -v zcash-trust-regtest-target:/target:ro \
 -v zcash-trust-regtest-public:/public debian:bookworm-slim sh -ec '
  test -x /target/release/zair || { echo "Run sh regtest/build.sh to build the pinned ZAIR backend." >&2; exit 2; }
  if [ ! -s /public/orchard.params ]; then
    /target/release/zair setup orchard --params-out /public/orchard.params >&2
  fi
 '
if [ "$mode" = --test ]; then
 docker run --rm --network none -v zcash-trust-gate2-src:/src:ro \
  -v zcash-trust-gate2-target:/cli:ro -v zcash-trust-regtest-target:/backend:ro \
  -v zcash-trust-regtest-public:/public:ro debian:bookworm-slim \
  sh /src/gate2/tests/run-cases.sh /src/gate2/cases /cli/release/zcash-trust-verify /backend/release/zair /public/orchard.params
else
 docker run --rm -i --network none -v zcash-trust-gate2-target:/cli:ro \
  -v zcash-trust-regtest-target:/backend:ro -v zcash-trust-regtest-public:/public:ro \
  debian:bookworm-slim sh -ec '
   head -c 524289 > /tmp/bundle.json
   exec /cli/release/zcash-trust-verify /tmp/bundle.json /backend/release/zair /public/orchard.params
  ' < "$mode"
fi
