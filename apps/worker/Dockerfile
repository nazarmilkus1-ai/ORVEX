FROM rust:1.85-bookworm@sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4 AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release --locked -p orvex-worker

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime
ARG DEBIAN_SNAPSHOT=20261210T000000Z
RUN set -eux; \
    rm -f /etc/apt/sources.list /etc/apt/sources.list.d/*.sources /etc/apt/sources.list.d/*.list; \
    printf '%s\n' \
      "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/${DEBIAN_SNAPSHOT}/ bookworm main" \
      "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/${DEBIAN_SNAPSHOT}/ bookworm-updates main" \
      "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian-security/${DEBIAN_SNAPSHOT}/ bookworm-security main" \
      > /etc/apt/sources.list.d/orvex-snapshot.list; \
    apt-get -o Acquire::Retries=3 update; \
    apt-get install -y --no-install-recommends ca-certificates; \
    rm -rf /var/lib/apt/lists/*; \
    useradd --system --uid 10001 --create-home orvex; \
    mkdir -p /usr/share/doc/orvex
COPY --from=builder /workspace/target/release/orvex-worker /usr/local/bin/orvex-worker
COPY docs/legal/THIRD_PARTY_NOTICES.md /usr/share/doc/orvex/THIRD_PARTY_NOTICES.md
USER orvex
HEALTHCHECK --interval=15s --timeout=5s --start-period=20s --retries=6 CMD ["/usr/local/bin/orvex-worker", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/orvex-worker"]
