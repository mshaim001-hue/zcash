# syntax=docker/dockerfile:1
FROM rust:1.85.1-bookworm AS build
RUN rustup toolchain install 1.100.1 --profile minimal
WORKDIR /code
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY web/ web/
COPY fixtures/ fixtures/
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/code/target \
  cargo +1.100.1 test --locked --release && \
  cargo +1.100.1 build --locked --release && \
  install -m 755 target/release/zcash-trust /usr/local/bin/zcash-trust && install -m 644 Cargo.lock /usr/local/share/zcash-trust.Cargo.lock
FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
  && useradd -r -u 10001 -s /usr/sbin/nologin verifier
COPY --from=build /usr/local/bin/zcash-trust /usr/local/bin/zcash-trust
COPY --from=build /usr/local/share/zcash-trust.Cargo.lock /usr/local/share/zcash-trust.Cargo.lock
USER verifier
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/zcash-trust"]

