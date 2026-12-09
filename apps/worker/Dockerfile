FROM rust:1.85-bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release -p orvex-worker

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home orvex
COPY --from=builder /workspace/target/release/orvex-worker /usr/local/bin/orvex-worker
USER orvex
ENTRYPOINT ["/usr/local/bin/orvex-worker"]
