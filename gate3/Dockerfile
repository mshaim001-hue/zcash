FROM rust:1.85.1-bookworm AS rust-build
RUN apt-get update -qq && apt-get install -y --no-install-recommends protobuf-compiler pkg-config clang && rm -rf /var/lib/apt/lists/*
RUN git clone --quiet https://github.com/equilibriumco/zair.git /zair && git -C /zair checkout --quiet --detach 902d1a01009e9ccd3b70eba8b78bb5ef7d64f7e9
COPY regtest/zair-regtest.patch /zair-regtest.patch
RUN git -C /zair apply /zair-regtest.patch && cd /zair && cargo +1.85.1 build --locked -j 4 --release -p zair-cli --features prove
WORKDIR /app
COPY regtest/fixtures ./regtest/fixtures
COPY gate2/Cargo.toml gate2/Cargo.lock ./gate2/
COPY gate2/src ./gate2/src
RUN cd gate2 && cargo +1.85.1 build --locked -j 4 --release
RUN mkdir -p /data && /zair/target/release/zair setup orchard --params-out /data/orchard.params

FROM node:22-bookworm-slim AS web-build
WORKDIR /web
COPY gate3/web/package.json gate3/web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY gate3/web/ ./
RUN npm run build && cp index.html dist/

FROM golang:1.24-bookworm AS api-build
WORKDIR /api
COPY gate3/api/ ./
RUN go test ./... && CGO_ENABLED=0 go build -trimpath -o /out/zcash-trust-api .

FROM python:3.13-slim-bookworm AS fixture-build
COPY gate2/fixtures/valid.json /valid.json
COPY gate2/tests/generate_cases.py /generate.py
RUN python /generate.py /valid.json /cases

FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y --no-install-recommends wget && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=rust-build /zair/target/release/zair /app/bin/zair
COPY --from=rust-build /app/gate2/target/release/zcash-trust-verify /app/bin/zcash-trust-verify
COPY --from=rust-build /data/orchard.params /app/data/orchard.params
COPY --from=api-build /out/zcash-trust-api /app/bin/zcash-trust-api
COPY --from=web-build /web/dist /app/web
COPY --from=fixture-build /cases /app/data/examples
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/app/bin/zcash-trust-api"]
