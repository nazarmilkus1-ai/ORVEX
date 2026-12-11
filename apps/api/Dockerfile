FROM rust:1.85-bookworm@sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4 AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release --locked -p orvex-api

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home orvex \
    && mkdir -p /usr/share/doc/orvex
COPY --from=builder /workspace/target/release/orvex-api /usr/local/bin/orvex-api
COPY docs/legal/THIRD_PARTY_NOTICES.md /usr/share/doc/orvex/THIRD_PARTY_NOTICES.md
USER orvex
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/orvex-api"]
