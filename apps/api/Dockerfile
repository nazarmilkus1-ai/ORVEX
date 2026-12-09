FROM rust:1.85-bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release -p orvex-api

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home orvex
COPY --from=builder /workspace/target/release/orvex-api /usr/local/bin/orvex-api
USER orvex
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/orvex-api"]
