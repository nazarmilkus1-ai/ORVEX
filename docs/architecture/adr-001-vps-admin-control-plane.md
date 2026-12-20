# ADR-001: ORVEX VPS Admin Control Plane

- **Status:** Proposed
- **Date:** 2026-12-16
- **Scope:** Standalone VPS administration MCP for the user's Oracle Linux host
- **Implementation branch:** `feature/vps-admin-control-plane`
- **Baseline:** `feature/vps-mcp` at `83e2d6aa734889c8e9dc0e9c83604b0160524c6bcd8a2c2884c02bf5e51a3ad2`

## Context

The existing VPS MCP in PR #10 is deliberately read-only. It exposes four host diagnostic tools and runs as the unprivileged `orvex-mcp` account. It has no shell execution, arbitrary file access, service management, Docker lifecycle operations, or host mutation.

That design does not meet the user's primary requirement: an AI operator must be able to administer the Oracle Linux VPS through MCP, execute requested operations on the host, and verify their results. The target is broad administrative authority, including root operations. This ADR replaces read-only monitoring as the product direction. It does not authorize installation on the live VPS, production deployment, or PR merge.

## Decision drivers

1. Actual host-side execution, not command suggestions for manual copy/paste.
2. Broad Linux administration, including root privileges and arbitrary shell commands.
3. A private remote MCP path that does not expose a root service to the public network.
4. Verifiable command results, process cancellation, bounded resource use, and useful audit records.
5. Secrets and credentials must be usable for explicitly requested operations without routinely copying their values into model context or logs.
6. Ordinary reversible administration must not be blocked by a blanket read-only policy or a global command allowlist.
7. Destructive or access-breaking operations need an explicit human approval step and recovery planning where feasible.

## Goals

- Execute arbitrary non-interactive Linux shell commands with root authority when requested.
- Read, create, edit, move, copy, search, and delete files and directories across the host filesystem.
- Manage systemd services and journal logs.
- Inspect and manage processes.
- Manage Docker and Docker Compose resources.
- Manage system packages, users/groups, storage, network and firewall settings.
- Read and update configuration and secret files on explicit request.
- Run bounded long-running jobs with status, output retrieval, and cancellation.
- Perform multi-step administration while checking the resulting system state.
- Provide a secure, installable service pair and a verified MCP-over-Tunnel connection.

## Non-goals for the first implementation

- A public SSH replacement or public TCP listener on the VPS.
- A web-based root console.
- A multi-tenant authorization product for arbitrary third-party machines. The initial deployment targets one user-controlled VPS.
- A read-only-only mode as the final product.
- Claiming that CI or a disposable staging run proves the user's live VPS is connected.

## Architecture decision

Use two local services with a narrow Unix-domain-socket boundary.

### 1. MCP Gateway

- Runs as the dedicated unprivileged system user `orvex-mcp`.
- Hosts the MCP Streamable HTTP endpoint on `127.0.0.1:8787`.
- Exposes diagnostics and administrative tools to the MCP client.
- Requires `X-Orvex-Internal-Key` on every `/mcp` request. The key is loaded at startup from `/etc/orvex-shared/internal-key`; comparison uses a constant-time byte loop. The health endpoint remains available without the key.
- Does not run as root and does not directly spawn privileged host commands.
- Forwards versioned operation requests to the local Privileged Executor over a Unix domain socket.
- Returns the real operation result, including exit status and bounded stdout/stderr, to the MCP client.
- Runs with the primary group `orvex-mcp` for Executor socket access and supplementary group `orvex-mcp-tunnel` for the shared internal key.

### 2. Privileged Executor

- Runs as a dedicated root-owned systemd service.
- Listens only on a Unix domain socket such as `/run/orvex-admin-executor/control.sock`. It has no TCP listener.
- The socket directory is root-owned and not writable by the Gateway. The socket grants connect access only to the Gateway service account/group.
- Uses Linux peer credentials (for example, `SO_PEERCRED`) to verify the connecting process UID. Filesystem socket permissions alone are not the complete authentication check.
- Accepts only versioned, typed IPC requests. It never accepts an unauthenticated network request.
- Executes operations with the host privileges required by the requested task.
- Records audit metadata without recording secret values, file contents, environment values, stdin, or command output.
- Applies operation timeouts, output limits, concurrency limits, and child-process cleanup.

The Gateway-to-Executor socket is the privilege boundary. Compromise of the Gateway or the MCP credential effectively grants the remote caller the administrative capabilities exposed by the Executor. This is intentional authority, so access to the Tunnel credential, Gateway account, deployment bundle, and audit logs must be treated as high privilege.

### 3. Secure MCP Tunnel

- Runs as the separate unprivileged system user `orvex-tunnel`, not as `orvex-mcp`.
- Uses `MCP_EXTRA_HEADERS` to inject `X-Orvex-Internal-Key: file:/etc/orvex-shared/internal-key` into requests sent to the configured MCP HTTP origin. The Tunnel Client documents `file:`-backed static MCP header values and scopes them to the MCP server origin.
- The shared key file is root-owned, group `orvex-mcp-tunnel`, mode `0640`. The shared directory is root-owned, group `orvex-mcp-tunnel`, mode `0750`. Gateway and Tunnel have this group as a supplementary group.
- Tunnel is not a member of `orvex-mcp`; it cannot connect to the Executor socket. The root Executor socket group remains `orvex-mcp`.
- The MCP endpoint remains loopback-only; no inbound firewall port is opened.
- The installer preserves an existing Tunnel environment file, migrates it to `/etc/orvex-tunnel/tunnel.env`, and adds the file-backed internal header without printing the runtime API key or shared token.
- Runtime credentials stay in permission-restricted files. Never commit them or paste them into chat.

### 4. IPC protocol

Use a versioned, length-prefixed JSON request/response protocol over the Unix socket.

Each request includes:
- protocol version;
- unique request ID;
- operation kind;
- typed operation arguments;
- timeout and output budget where applicable.

Each response includes:
- matching request ID and protocol version;
- success/error category;
- operation status;
- exit code for process execution;
- bounded stdout/stderr or structured result;
- truncation indicators and job ID when applicable.

Reject unknown protocol versions, malformed frames, oversized messages, and invalid argument values. The IPC server must handle disconnects and concurrent requests without confusing response IDs.

Suggested initial limits (tune using tests):
- request frame: 1 MiB maximum;
- response frame: 4 MiB maximum;
- default command timeout: 60 seconds;
- configurable command timeout: up to 15 minutes for the first release;
- bounded concurrent jobs and bounded retained job output;
- terminate the complete child process group on cancellation/timeout, escalating from TERM to KILL after a grace period.

For longer operations, return a job ID and expose status/output/cancel tools. Do not leave untracked child processes running after Gateway disconnects or service restart.

## Administrative tool surface

The tool names below are proposed. Final names and schemas should be checked against the selected MCP/Rust crate version before implementation.

### Execution
- `exec_command`: arbitrary Bash command, optional working directory, explicit environment map, stdin, timeout, and output limit.
- `exec_status`, `exec_output`, `exec_cancel`: inspect, retrieve, and cancel long-running jobs.
- Use a minimal, predictable child environment by default. Do not automatically dump the Executor's own environment into tool results. Caller-supplied environment values are not written to logs.

### Filesystem
- `read_file`, `write_file`, `edit_file`, `list_directory`, `search_files`, `create_directory`, `move_path`, `copy_path`, `delete_path`.
- Support text and binary data with explicit encoding/base64 behavior, offset/length reads, and clear truncation metadata.
- Use atomic temp-file-and-rename writes where suitable.
- Do not impose an artificial home-directory sandbox: the user requires host-wide administration.
- Sensitive file reads are explicit tool operations. The tool description must warn that returned contents enter model context. Audit logs must never store file contents.

### System and services
- `systemd_status`, `systemd_start`, `systemd_stop`, `systemd_restart`, `systemd_enable`, `systemd_disable`, `service_logs`.
- `process_list`, `process_inspect`, `process_signal`.
- `docker_ps`, `docker_inspect`, `docker_logs`, `docker_exec`, and Docker/Compose lifecycle and resource tools.
- `package_query`, `package_install`, `package_update`, `package_remove`.
- Host, storage, network, firewall, user/group, backup/restore, reboot, and shutdown operations.

Typed tools should make common tasks easier to validate and verify. They must not replace or secretly narrow the general shell tool.

## Risk and approval model

The system is intentionally administrative, not read-only. Do not require a confirmation for every command or every reversible change.

- Routine inspection and ordinary reversible changes run when the user has requested them.
- High-impact or difficult-to-reverse actions require a separate explicit human approval before execution. Examples include destructive disk/filesystem operations, bulk deletion, irreversible data removal, disabling the only remote access path, firewall changes that risk lockout, restore-overwrite operations, reboot, and shutdown.
- Show the exact target and effect in the approval request. Approval must be scoped to that operation, not a generic unlimited grant.
- The `exec_command` tool advertises `readOnlyHint=false` and `destructiveHint=true` via MCP ToolAnnotations. These are client-facing hints, not server-side enforcement. The MCP client controls any confirmation UI. Do not implement a model-controlled boolean such as `force=true` as the sole approval mechanism.
- Before configuration changes, create a backup or rollback plan when feasible. Verify service health or the resulting setting after applying the change.
- Never silently retry an operation that could duplicate an irreversible effect.

## Secrets and audit

- Support explicitly requested reading and editing of environment files and secret-bearing configuration.
- Sensitive reads must be explicit and clearly marked because returned values become part of the model context.
- Prefer using a secret in-place (for example, passing a secret reference to a child process or updating a service environment file) over returning it to chat when the task does not require disclosure.
- Never write secret values, environment values, stdin, file contents, or raw command output to audit logs.
- Audit records should include timestamp, request ID, authenticated caller identity, operation category, redacted command summary or command hash, target paths/resource identifiers, exit status, duration, and whether postcondition verification passed.
- Protect and rotate logs. Do not claim tamper-proof audit storage when the log is maintained on the same root-controlled host.

## Deployment and systemd design

- Keep the Gateway and Tunnel client under the existing `orvex-mcp` service account.
- Install the Executor binary and unit as root-owned files.
- Provide a separate Executor service and its runtime socket directory. Use restrictive directory/socket permissions and peer-credential verification.
- The Executor needs host-wide filesystem and network access to satisfy the requirement. Do not copy the old Gateway unit's `ProtectSystem=strict`, empty capability set, or other read-only sandbox into the Executor. Apply only restrictions that have been tested not to defeat required administrative operations.
- Gateway and Executor need independent health checks and restart behavior.
- Install/update must validate architecture and binary checksums, preserve configuration and credentials, and support rollback.
- Uninstall must not delete user data, backups, or unrelated Docker resources.

## Implementation sequence

1. **Repository baseline:** re-check branch, PR, commit SHA, dependencies, service units, installers, and current CI. Preserve the existing read-only implementation as a known baseline.
2. **Protocol and Executor design:** settle Rust types, IPC framing, peer credential verification, process-group handling, error model, and test fixtures.
3. **Executor foundation:** add the root service, UDS listener, peer credential validation, audit events, request framing, and health checks.
4. **Command execution:** implement arbitrary non-interactive shell execution, explicit environment, working directory, timeout, output caps, job status, output retrieval, and cancellation.
5. **Filesystem:** implement host-wide read/write/edit/list/search/move/copy/delete with atomic writes and sensitive-read handling.
6. **Typed administration:** add systemd, processes, Docker, packages, network/firewall, storage, users/groups, and backup/power tools.
7. **Gateway integration:** expose MCP tools, forward requests over UDS, handle failures and disconnected jobs, and return verifiable results.
8. **Security tests:** verify loopback-only Gateway, UDS permission and peer UID checks, malformed/oversized IPC frames, timeout cleanup, audit redaction, and approval paths.
9. **CI and disposable staging:** run format, clippy, unit/integration tests, ARM64/GLIBC-compatible builds, package checks, and a disposable Linux staging smoke test. CI success is not live VPS access.
10. **Installer and live verification:** prepare install/upgrade/rollback. Install only after separate user authorization. Then prove end-to-end operation on the Oracle VPS using a harmless command, test-file lifecycle, and a disposable test service.
11. **Operational readiness:** document Tunnel setup, credential rotation, logs, backup/restore, recovery, and emergency access.

## Acceptance criteria

The Admin Control Plane is not complete until all of the following are true:

- The remote MCP client discovers the administrative tools through the actual configured Tunnel.
- A request to `/mcp` without `X-Orvex-Internal-Key` receives HTTP 401.
- A request through Tunnel with the file-backed internal key is accepted by the Gateway, and the Tunnel service account cannot write/connect to the Executor socket.
- A harmless command is executed on the real Oracle VPS and its true stdout, stderr, and exit code are returned.
- A second operation independently verifies the command's postcondition.
- The system can create, read, modify, and remove a test file on the VPS.
- The Gateway can request a root operation through the Executor, and peer-credential checks reject an unauthorized local process.
- A test systemd service and a disposable Docker workload can be inspected and controlled.
- A timed-out or cancelled command leaves no unintended child process.
- Audit records exist and contain no secret values or command output.
- The installer and rollback path are verified for the actual VPS architecture.
- The user explicitly authorizes live installation and any production changes. PR merge remains a separate decision.

## Current repository state verified before this ADR

- PR #10 is open, draft, unmerged, and targets `main`.
- PR #10 head is `83e2d6aa734889c8e9dc0e9c83604b0160524c6bcd8a2c2884c02bf5e51a3ad2`.
- PR #10 description and source implement only four read-only tools: `host_overview`, `disk_usage`, `network_summary`, and `top_processes`.
- `apps/vps-mcp/src/main.rs` rejects non-loopback binds and registers only those diagnostic tools.
- `deploy/vps-mcp/orvex-vps-mcp.service` runs as `orvex-mcp`, requires the Executor, loads the shared key, and stays loopback-only.
- `deploy/vps-mcp/tunnel-client.service` runs as `orvex-tunnel`, with only supplementary access to the internal-key group.
- The installer creates the shared key, migrates Tunnel configuration, verifies the account/socket permissions, and installs all three units together.
- The verified head's earlier CI and disposable staging results are recorded in the ORVEX Notion journal. Those results do not verify the new Executor, live installation, or the actual Tunnel connection.
- No direct SSH/shell tool to the user's Oracle VPS is available in this working session. Do not claim VPS access or perform live host changes through GitHub.
- The user confirmed that a custom MCP setup is available in their ChatGPT interface. Do not treat plan restrictions as a blocker; verify the actual connection path in the user's environment.

## Consequences

Positive:
- The architecture directly supports the required administrative authority.
- The root-capable component has no network listener; the Gateway remains unprivileged.
- IPC, process lifecycle, logging, and verification are explicit design concerns rather than assumptions.
- The design supports typed tools and arbitrary shell without making typed tools an artificial command allowlist.

Trade-offs:
- The Executor and its Gateway trust relationship become security-critical.
- Root shell capability means a compromised MCP credential can cause host-wide damage; protecting the Tunnel credential and requiring approval for high-impact operations are essential.
- The two-service design adds installation, systemd, IPC, and recovery complexity.
- Real VPS access cannot be claimed until the user-authorized installation and Tunnel end-to-end test pass.

## Open implementation questions

- Confirm the Tunnel client's exact header/identity forwarding behavior before finalizing Gateway authentication.
- Choose a maintained Rust crate/API for safe Unix peer-credential inspection and bounded framed IPC.
- Decide whether PTY/interactive terminal support belongs in the first release or a later extension. The first command runner is non-interactive.
- Confirm the Oracle Linux 9 ARM64 service-manager and package-manager behavior in disposable staging before building the live installer.
