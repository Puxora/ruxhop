FROM rust:1-bookworm AS builder
WORKDIR /src
COPY . .
RUN cargo build --locked --release -p ruxhop-relay

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && useradd -r -u 10001 relay && install -d -o relay -g relay /var/lib/ruxhop
COPY --from=builder /src/target/release/ruxhop-relay /usr/local/bin/
USER relay
WORKDIR /var/lib/ruxhop
EXPOSE 3340
ENTRYPOINT ["/usr/local/bin/ruxhop-relay"]
