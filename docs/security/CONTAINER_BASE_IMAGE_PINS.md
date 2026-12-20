# Container base-image digest pins

Date: 2026-12-11

## Scope

The API and Worker Dockerfiles now pin every `FROM` image to a verified multi-platform image-index digest. The human-readable tags remain beside the digest for maintainability. Docker resolves the requested platform from the pinned index.

| Dockerfile | Stage | Reference | Pinned index digest |
|---|---|---|---|
| `apps/api/Dockerfile` | builder | `rust:1.85-bookworm` | `sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` |
| `apps/api/Dockerfile` | runtime | `debian:bookworm-slim` | `sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| `apps/worker/Dockerfile` | builder | `rust:1.85-bookworm` | `sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` |
| `apps/worker/Dockerfile` | runtime | `debian:bookworm-slim` | `sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |

## Registry evidence

- Rust 1.85 Bookworm: Docker Hub identifies `e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4` as the multi-platform index digest for `rust:1.85-bookworm`. https://hub.docker.com/layers/library/rust/1.85-bookworm/images/sha256-bf7d87666c4da6eace19e06d21bc4859c6e2a5c97a21ac273b0e082112753cf0
- Debian Bookworm slim: Docker Official Images repo-info records index digest `e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e`. https://github.com/docker-library/repo-info/blob/master/repos/debian/remote/bookworm-slim.md

## Platform and remaining reproducibility limits

- The current GitHub Actions build runner is Linux x86_64; the image build therefore exercises `linux/amd64`. The pinned references are multi-platform indexes, not amd64-only child manifests.
- Pinning a base image fixes its starting image bytes. It does not pin packages fetched later during a Docker build.
- API and Worker install `ca-certificates` and `curl` (API) or `ca-certificates` (Worker) from the fixed Debian snapshot request described below, without explicit package-version pins. Review the installed versions in each fresh image audit artifact. Full byte-for-byte reproducibility remains separate from repository snapshotting.
- Rust builder stages are pinned by their image-index digests. Application dependency locks remain separately verified by the dependency-lock workflow.
- Re-run the full Container Build and inspect fresh SBOM/audit artifacts after these changes. Do not treat the old runtime SBOMs as inventories for the newly pinned images.

This is a technical supply-chain record, not a security certification or release approval.


## Debian runtime package snapshot

Date: 2026-12-11

The API and Worker runtime stages use the same fixed Debian snapshot request:

- Snapshot ID: `20261210T000000Z`.
- Main archive: `https://snapshot.debian.org/archive/debian/20261210T000000Z/`.
- Security archive: `https://snapshot.debian.org/archive/debian-security/20261210T000000Z/`.
- Suites: `bookworm`, `bookworm-updates`, and `bookworm-security`.
- Component: `main`.
- APT source entries set `check-valid-until=no` because archived Release metadata expires by design. APT signature verification remains enabled. The build does not set `AllowInsecureRepositories`, `AllowUnauthenticated`, or disable GPG checks.
- The runtime Dockerfiles remove the moving base-image source definitions before writing the snapshot-only source list. Package installation is then resolved against this fixed archive request.

The snapshot service documents timestamped archive URLs and explains that, when an exact import timestamp is unavailable, it serves the latest import before the requested time. The requested ID is therefore recorded as part of the build input. Review the actual Release metadata and installed package versions in every fresh image audit artifact.

### Updating the snapshot

1. Choose a deliberate UTC snapshot ID and update `DEBIAN_SNAPSHOT` in both `apps/api/Dockerfile` and `apps/worker/Dockerfile` together.
2. Build both images and confirm APT resolves all three suites from the snapshot URLs.
3. Record the installed package versions and Release metadata from the fresh image audit artifacts.
4. Re-run the full Container Build, staging smoke tests, and SBOM/license audit.
5. Review security fixes included since the previous snapshot before approving the update.

This pins the Debian package repository state used by the API and Worker runtime stages. It does not make the entire build byte-for-byte reproducible by itself: the builder toolchains, package manager behavior, timestamps, generated artifacts, and other external build inputs remain separate concerns.
