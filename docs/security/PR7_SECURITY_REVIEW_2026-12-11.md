# ORVEX PR #7 security review

Date: 2026-12-11
Reviewed head before remediation: `fcf4f0bcaf8528caa628bda2bd982cd9cff23c08d52d1b3154bb812b93fd5159`
Remediation commit: `5147eb6b2de72b40002a2d0baba04e3e634405e4c962e77aea3baba2f0528940`

## Scope

Reviewed the PR workflows, container build definitions, staging Compose/preflight/smoke scripts, Paper artifact verification scripts, runtime image audit script, dependency notice generator, and the latest API/Worker/Dashboard runtime SBOM artifacts.

This is a focused static review. It is not a penetration test, full source-code audit, or security certification.

## Findings

### Fixed: third-party notice generator followed symlinks outside package roots

File: `scripts/generate_third_party_notices.py`

The original `legal_files()` resolved discovered legal-file paths before validating their location. A dependency package could provide a symlink named `LICENSE` or `NOTICE` pointing outside its own package directory. The generator then read that target and embedded its contents in a CI artifact. This created a potential build-workspace data disclosure path.

The fix rejects symlinks in every path component, resolves candidates strictly, enforces containment within the package root, and checks file size before reading. The same guard applies to explicit Cargo `license_file` metadata and recursively discovered files.

Regression check: an external symlink and an explicit symlink were rejected; a normal in-tree NOTICE file was accepted.

### Medium: GitHub Actions are not consistently pinned to immutable commits

The reviewed workflows pin `anchore/sbom-action` to a full commit SHA, but use mutable tags for `actions/checkout@v4`, `actions/setup-java@v4`, `actions/setup-node@v4`, `actions/upload-artifact@v4`, `gradle/actions/setup-gradle@v4`, and `dtolnay/rust-toolchain@stable`.

Risk: a changed upstream tag or compromised action release could alter CI behavior. Pin each action to a verified full commit SHA and update pins deliberately.

### Low: checkout credential persistence is not disabled

The dependency-lock workflow uses `actions/checkout` with a read-only `GITHUB_TOKEN` and does not set `persist-credentials: false`. The token is not needed for the subsequent local `git diff` check. Disable credential persistence to reduce exposure to build scripts and dependency lifecycle hooks.

## Controls observed

- Workflow-level permissions are restricted to `contents: read`.
- Dependency-lock workflow skips pull requests from forks; the container and Paper workflows do not receive repository secrets in the inspected job steps.
- Container base images are pinned by digest.
- API and Worker runtime package sources use a dated Debian snapshot with APT signature verification still enabled.
- API and Worker containers run as non-root UID 10001.
- Staging service ports bind to loopback; PostgreSQL is not published to the host.
- Staging creates disposable random database, JWT, and TOTP secrets and tears down volumes after the test.
- Paper API resolved artifacts are checked against committed SHA-256 values; the upstream coordinate remains a mutable SNAPSHOT, so publisher identity is not established.
- The staging Paper test explicitly uses `online-mode=false`; this is test-only and must not be copied into production server configuration.

## Remaining review limits

- No dynamic penetration test or full review of API authorization, WebSocket authentication, rate limits, session revocation, or secrets lifecycle was performed in this PR-focused pass.
- No production deployment or production secret handling was tested.
- The dependency lock workflow and security fix need fresh green CI on the remediation commit.
- License inventory is separate from security approval.

## Disposition

The symlink escape is fixed in the PR branch. The action pinning and checkout credential settings remain hardening recommendations. Do not treat this report as complete security clearance or merge approval.
