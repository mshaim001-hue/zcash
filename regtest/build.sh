#!/bin/sh
# Verified on an Apple Silicon Mac with Docker Compose, Git and Go.
set -eu
cd "$(dirname "$0")"
umask 077
mkdir -p .build
if [ ! -d .build/zair/.git ]; then
 git clone https://github.com/equilibriumco/zair.git .build/zair
 (cd .build/zair; git checkout --detach 902d1a01009e9ccd3b70eba8b78bb5ef7d64f7e9; git apply ../../zair-regtest.patch)
fi
if [ ! -d .build/lightwalletd/.git ]; then
 git clone --branch v0.4.18 --depth 1 https://github.com/zcash/lightwalletd.git .build/lightwalletd
fi
mkdir -p .build/image
(cd .build/lightwalletd
 test "$(git rev-parse HEAD)" = 8c4c83aa8d9727c9669fe8e8b80b4ff62d6c95f0
 CGO_ENABLED=0 GOOS=linux GOARCH=arm64 go build -o ../image/lightwalletd .)
printf '%s\n' 'FROM debian:bookworm-slim' 'COPY lightwalletd /usr/local/bin/lightwalletd' > .build/image/Dockerfile
docker build --platform linux/arm64 -t zcash-trust-regtest-lightwalletd:v0.4.18-arm64 .build/image
tar -C .build/zair --exclude=.git --exclude=target -cf - . |
 docker run --rm -i --network none -v zcash-trust-regtest-zair-src:/src debian:bookworm-slim tar -xf - -C /src
docker run --rm -v zcash-trust-regtest-zair-src:/src -v zcash-trust-regtest-target:/target \
 -v zcash-trust-regtest-cargo:/usr/local/cargo/registry -v zcash-trust-regtest-git:/usr/local/cargo/git \
 -w /src -e CARGO_TARGET_DIR=/target rust:1.85.1-bookworm sh -ec '
 apt-get -qq update
 apt-get -qq install -y --no-install-recommends protobuf-compiler pkg-config clang >/dev/null
 cargo +1.85.1 build --locked -j 4 --release -p zair-cli --features prove
 '
