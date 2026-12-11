# Container base-image digest pins

Date: 2026-12-11

## Scope

The API, Worker, and Dashboard Dockerfiles now pin every `FROM` image to a verified multi-platform image-index digest. The human-readable tags remain beside the digest for maintainability. Docker resolves the requested platform from the pinned index.

| Dockerfile | Stage | Reference | Pinned index digest |
|---|---|---|---|
| `apps/api/Dockerfile` | builder | `rust:1.85-bookworm` | `sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` |
| `apps/api/Dockerfile` | runtime | `debian:bookworm-slim` | `sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| `apps/worker/Dockerfile` | builder | `rust:1.85-bookworm` | `sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` |
| `apps/worker/Dockerfile` | runtime | `debian:bookworm-slim` | `sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| `apps/dashboard/Dockerfile` | builder | `node:22-bookworm-slim` | `sha256:bb1bfa8eeb0ecbb463fc52f1b689d147b73f53cc57ab6cf0d22eb27504e27070` |
| `apps/dashboard/Dockerfile` | runtime | `nginx:1.27-alpine` | `sha256:65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10` |

## Registry evidence

- Rust 1.85 Bookworm: Docker Hub identifies `e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` as the multi-platform index digest for `rust:1.85-bookworm`. https://hub.docker.com/layers/library/rust/1.85-bookworm/images/sha256-bf7d87666c4da6eace19e06d21bc4859c6e2a5c97a21ac273b0e082112753cf0
- Debian Bookworm slim: Docker Official Images repo-info records index digest `e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e`. https://github.com/docker-library/repo-info/blob/master/repos/debian/remote/bookworm-slim.md
- Node 22 Bookworm slim: Docker Official Images repo-info records index digest `bb1bfa8eeb0ecbb463fc52f1b689d147b73f53cc57ab6cf0d22eb27504e27070`. https://github.com/docker-library/repo-info/blob/master/repos/node/remote/22-bookworm-slim.md
- Nginx 1.27 Alpine: Docker Hub identifies `65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10` as the multi-platform index digest. https://hub.docker.com/layers/library/nginx/1.27-alpine/images/sha256-62223d644fa234c3a1cc785ee14242ec47a77364226f1c811d2f669f96dc2ac8

## Platform and remaining reproducibility limits

- The current GitHub Actions build runner is Linux x86_64; the image build therefore exercises `linux/amd64`. The pinned references are multi-platform indexes, not amd64-only child manifests.
- Pinning a base image fixes its starting image bytes. It does not pin packages fetched later during a Docker build.
- API and Worker still run `apt-get update` followed by installation of `ca-certificates` and `curl` (API) or `ca-certificates` (Worker). These repository package versions are not locked to a Debian snapshot or explicit package versions. Full byte-for-byte reproducibility remains open until package sources/versions are pinned.
- Rust and Node builder stages are pinned by their image-index digests. Application dependency locks remain separately verified by the dependency-lock workflow.
- Re-run the full Container Build and inspect fresh SBOM/audit artifacts after these changes. Do not treat the old runtime SBOMs as inventories for the newly pinned images.

This is a technical supply-chain record, not a security certification or release approval.
