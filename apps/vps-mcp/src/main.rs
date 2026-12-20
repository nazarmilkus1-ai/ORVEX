mod executor_client;

use std::{collections::BTreeMap, error::Error, fs, net::SocketAddr, sync::Arc};

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Request as HttpRequest, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response as HttpResponse},
    routing::get,
};
use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde::{Deserialize, Serialize};
use sysinfo::{CpuRefreshKind, Disks, Networks, System};
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

const DEFAULT_BIND: &str = "127.0.0.1:8787";
const MAX_PROCESS_ROWS: usize = 20;

#[derive(Clone)]
struct HostTools {
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

#[derive(Serialize)]
struct HostOverview {
    hostname: Option<String>,
    operating_system: Option<String>,
    os_version: Option<String>,
    kernel_version: Option<String>,
    uptime_seconds: u64,
    cpu_count: usize,
    cpu_models: Vec<String>,
    load_average_one: f64,
    load_average_five: f64,
    load_average_fifteen: f64,
    memory_total_bytes: u64,
    memory_used_bytes: u64,
    memory_available_bytes: u64,
    memory_used_percent: f64,
    swap_total_bytes: u64,
    swap_used_bytes: u64,
}

#[derive(Serialize)]
struct DiskUsage {
    device: String,
    mount_point: String,
    filesystem: String,
    total_bytes: u64,
    available_bytes: u64,
    used_bytes: u64,
    used_percent: f64,
}

#[derive(Serialize)]
struct NetworkInterfaceUsage {
    interface: String,
    received_bytes_total: u64,
    transmitted_bytes_total: u64,
    received_packets_total: u64,
    transmitted_packets_total: u64,
    receive_errors_total: u64,
    transmit_errors_total: u64,
}

#[derive(Serialize)]
struct NetworkSnapshot {
    interface_count: usize,
    interfaces: Vec<NetworkInterfaceUsage>,
}

#[derive(Serialize)]
struct ProcessInfo {
    pid: u32,
    name: String,
    cpu_usage_percent: f32,
    memory_bytes: u64,
}

#[derive(Serialize)]
struct ProcessSnapshot {
    visible_process_count: usize,
    returned_process_count: usize,
    processes: Vec<ProcessInfo>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct TopProcessesArgs {
    /// Maximum number of rows to return. The server clamps this to 20.
    limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ExecCommandToolArgs {
    /// Full Linux shell command to execute as root on this VPS.
    command: String,
    /// Optional absolute or relative working directory.
    working_directory: Option<String>,
    /// Explicit environment variables for this command only. Values are not written to audit logs.
    environment: Option<BTreeMap<String, String>>,
    /// Command timeout in milliseconds. Defaults to 60000 and is capped at 900000.
    timeout_ms: Option<u64>,
    /// Maximum captured bytes per output stream. Defaults to 8192 and is capped at 32768.
    max_output_bytes: Option<usize>,
}

#[allow(clippy::cast_precision_loss)]
fn percentage(used: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64) * 100.0
    }
}

fn json_result<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value)
        .unwrap_or_else(|error| format!("Could not serialize result: {error}"))
}

fn process_limit(requested: Option<usize>) -> usize {
    requested.unwrap_or(10).clamp(1, MAX_PROCESS_ROWS)
}

fn is_loopback_bind(address: &SocketAddr) -> bool {
    address.ip().is_loopback()
}

#[tool_router]
impl HostTools {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Read-only summary of the Oracle Linux host: OS, kernel, uptime, CPU model/count, memory and swap. Does not expose environment variables or process command lines."
    )]
    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    async fn host_overview(&self) -> Result<CallToolResult, McpError> {
        let mut system = System::new();
        system.refresh_cpu_list(CpuRefreshKind::everything());
        system.refresh_memory();

        let total_memory = system.total_memory();
        let used_memory = system.used_memory();
        let load_average = System::load_average();
        let cpus = system
            .cpus()
            .iter()
            .map(|cpu| cpu.brand().to_owned())
            .filter(|brand| !brand.trim().is_empty())
            .collect::<Vec<_>>();

        let overview = HostOverview {
            hostname: System::host_name(),
            operating_system: System::name(),
            os_version: System::os_version(),
            kernel_version: System::kernel_version(),
            uptime_seconds: System::uptime(),
            cpu_count: system.cpus().len(),
            cpu_models: cpus,
            load_average_one: load_average.one,
            load_average_five: load_average.five,
            load_average_fifteen: load_average.fifteen,
            memory_total_bytes: total_memory,
            memory_used_bytes: used_memory,
            memory_available_bytes: system.available_memory(),
            memory_used_percent: percentage(used_memory, total_memory),
            swap_total_bytes: system.total_swap(),
            swap_used_bytes: system.used_swap(),
        };

        Ok(CallToolResult::success(vec![ContentBlock::text(
            json_result(&overview),
        )]))
    }

    #[tool(
        description = "Read-only disk usage for mounted filesystems. Reports device, mount point, filesystem and byte totals. Does not read file contents."
    )]
    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    async fn disk_usage(&self) -> Result<CallToolResult, McpError> {
        let disks = Disks::new_with_refreshed_list();
        let mut rows = disks
            .list()
            .iter()
            .map(|disk| {
                let total = disk.total_space();
                let available = disk.available_space();
                let used = total.saturating_sub(available);
                DiskUsage {
                    device: disk.name().to_string_lossy().into_owned(),
                    mount_point: disk.mount_point().display().to_string(),
                    filesystem: disk.file_system().to_string_lossy().into_owned(),
                    total_bytes: total,
                    available_bytes: available,
                    used_bytes: used,
                    used_percent: percentage(used, total),
                }
            })
            .collect::<Vec<_>>();

        rows.sort_by_key(|row| row.mount_point.clone());

        Ok(CallToolResult::success(vec![ContentBlock::text(
            json_result(&rows),
        )]))
    }

    #[tool(
        description = "Read-only network traffic counters for each interface. Returns interface names, total received/transmitted bytes and packets, and cumulative receive/transmit errors. Does not expose IP addresses, MAC addresses, sockets or packet contents."
    )]
    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    async fn network_summary(&self) -> Result<CallToolResult, McpError> {
        let networks = Networks::new_with_refreshed_list();
        let mut interfaces = networks
            .iter()
            .map(|(name, data)| NetworkInterfaceUsage {
                interface: name.to_owned(),
                received_bytes_total: data.total_received(),
                transmitted_bytes_total: data.total_transmitted(),
                received_packets_total: data.total_packets_received(),
                transmitted_packets_total: data.total_packets_transmitted(),
                receive_errors_total: data.total_errors_on_received(),
                transmit_errors_total: data.total_errors_on_transmitted(),
            })
            .collect::<Vec<_>>();

        interfaces.sort_by_key(|row| row.interface.clone());

        let snapshot = NetworkSnapshot {
            interface_count: interfaces.len(),
            interfaces,
        };

        Ok(CallToolResult::success(vec![ContentBlock::text(
            json_result(&snapshot),
        )]))
    }

    #[tool(
        description = "Execute a Linux Bash command on this VPS through the local root Privileged Executor. This runs with root authority and can change or delete host data, services, users, networking and containers. Use only for operations the user requested. The command runs non-interactively with a default 60-second timeout (maximum 15 minutes) and bounded stdout/stderr. Secrets in command output will be returned to the caller, so avoid printing secret values unless explicitly requested.",
        annotations(
            title = "Execute root command",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    async fn exec_command(
        &self,
        rmcp::handler::server::wrapper::Parameters(args): rmcp::handler::server::wrapper::Parameters<ExecCommandToolArgs>,
    ) -> Result<CallToolResult, McpError> {
        let request = executor_client::ExecCommandArgs {
            command: args.command,
            working_directory: args.working_directory,
            environment: args.environment.unwrap_or_default(),
            timeout_ms: args.timeout_ms,
            max_output_bytes: args.max_output_bytes,
        };

        match executor_client::execute(request).await {
            Ok(result) => Ok(CallToolResult::success(vec![ContentBlock::text(
                json_result(&result),
            )])),
            Err(error) => Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                "ORVEX Privileged Executor error: {error}"
            ))])),
        }
    }

    #[tool(
        description = "Read-only process summary, sorted by memory use. Returns only process name, PID, CPU percentage and memory bytes. It never exposes command-line arguments, environment variables or file contents. Maximum 20 processes."
    )]
    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    async fn top_processes(
        &self,
        rmcp::handler::server::wrapper::Parameters(args): rmcp::handler::server::wrapper::Parameters<TopProcessesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let limit = process_limit(args.limit);
        let mut system = System::new_all();
        tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL).await;
        system.refresh_all();

        let mut processes = system
            .processes()
            .iter()
            .map(|(pid, process)| ProcessInfo {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                cpu_usage_percent: process.cpu_usage(),
                memory_bytes: process.memory(),
            })
            .collect::<Vec<_>>();

        processes.sort_by_key(|process| std::cmp::Reverse(process.memory_bytes));
        processes.truncate(limit);

        let snapshot = ProcessSnapshot {
            visible_process_count: system.processes().len(),
            returned_process_count: processes.len(),
            processes,
        };

        Ok(CallToolResult::success(vec![ContentBlock::text(
            json_result(&snapshot),
        )]))
    }
}

#[allow(clippy::unused_async_trait_impl)]
#[tool_handler]
impl ServerHandler for HostTools {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::from_build_env())
            .with_instructions(
                "ORVEX VPS MCP provides host diagnostics and administrative tools through a local root Privileged Executor. The exec_command tool runs requested Linux commands with root authority. Its MCP metadata marks it as destructive; the MCP client controls confirmation UI. Command output is returned to the caller.",
            )
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(signal) => signal,
                Err(error) => {
                    tracing::error!(%error, "could not install SIGTERM handler");
                    let _ = tokio::signal::ctrl_c().await;
                    return;
                }
            };

        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::warn!(%error, "could not receive Ctrl+C signal");
                }
            }
            _ = terminate.recv() => {}
        }
    }

    #[cfg(not(unix))]
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "could not receive Ctrl+C signal");
    }
}

async fn health() -> &'static str {
    "ok"
}

fn load_internal_auth_token() -> Result<Arc<Vec<u8>>, Box<dyn Error + Send + Sync>> {
    let path = std::env::var("ORVEX_MCP_AUTH_TOKEN_FILE")
        .unwrap_or_else(|_| "/etc/orvex-shared/internal-key".to_owned());
    let token = fs::read_to_string(&path)?;
    let token = token.trim();
    if token.len() < 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(
            "ORVEX MCP internal token must contain at least 64 hexadecimal characters".into(),
        );
    }
    Ok(Arc::new(token.as_bytes().to_vec()))
}

fn constant_time_eq(expected: &[u8], presented: &[u8]) -> bool {
    if expected.len() != presented.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in expected.iter().zip(presented) {
        difference |= *left ^ *right;
    }
    difference == 0
}

async fn authenticate_mcp(
    State(expected_token): State<Arc<Vec<u8>>>,
    request: HttpRequest<Body>,
    next: Next,
) -> HttpResponse {
    if !request.uri().path().starts_with("/mcp") {
        return next.run(request).await;
    }

    let presented = request
        .headers()
        .get("x-orvex-internal-key")
        .and_then(|value| value.to_str().ok());

    if presented.is_some_and(|value| constant_time_eq(&expected_token, value.as_bytes())) {
        return next.run(request).await;
    }

    StatusCode::UNAUTHORIZED.into_response()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let filter = EnvFilter::try_from_env("RUST_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let bind = std::env::var("ORVEX_MCP_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_owned());
    let address: SocketAddr = bind.parse()?;
    if !is_loopback_bind(&address) {
        return Err("ORVEX VPS MCP must bind to a loopback address".into());
    }

    let internal_token = load_internal_auth_token()?;
    let cancellation = CancellationToken::new();
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts([address.to_string()])
        .enforce_origin_validation()
        .with_cancellation_token(cancellation.child_token());

    let mcp_service = StreamableHttpService::new(
        || Ok(HostTools::new()),
        LocalSessionManager::default().into(),
        config,
    );

    let app = Router::new()
        .route("/health/live", get(health))
        .route_service("/mcp", mcp_service)
        .layer(middleware::from_fn_with_state(
            internal_token,
            authenticate_mcp,
        ));

    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "ORVEX VPS MCP is listening on loopback");

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            cancellation.cancel();
        })
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_PROCESS_ROWS, is_loopback_bind, percentage, process_limit};

    #[test]
    fn percentage_handles_zero_total() {
        assert_eq!(percentage(10, 0), 0.0);
    }

    #[test]
    fn percentage_uses_byte_values() {
        assert_eq!(percentage(25, 100), 25.0);
    }

    #[test]
    fn process_limit_defaults_to_ten() {
        assert_eq!(process_limit(None), 10);
    }

    #[test]
    fn process_limit_clamps_to_safe_bounds() {
        assert_eq!(process_limit(Some(0)), 1);
        assert_eq!(
            process_limit(Some(MAX_PROCESS_ROWS + 100)),
            MAX_PROCESS_ROWS
        );
    }

    #[test]
    fn process_limit_preserves_valid_values() {
        assert_eq!(process_limit(Some(7)), 7);
    }

    #[test]
    fn internal_token_comparison_accepts_only_exact_matches() {
        assert!(super::constant_time_eq(
            b"0123456789abcdef",
            b"0123456789abcdef"
        ));
        assert!(!super::constant_time_eq(
            b"0123456789abcdef",
            b"0123456789abcdeg"
        ));
        assert!(!super::constant_time_eq(b"0123456789abcdef", b"short"));
    }

    #[test]
    fn bind_guard_accepts_ipv4_and_ipv6_loopback_only() {
        let ipv4 = "127.0.0.1:8787".parse().expect("valid IPv4 socket address");
        let ipv6 = "[::1]:8787".parse().expect("valid IPv6 socket address");
        let wildcard = "0.0.0.0:8787"
            .parse()
            .expect("valid wildcard socket address");
        let public = "192.0.2.10:8787"
            .parse()
            .expect("valid IPv4 socket address");

        assert!(is_loopback_bind(&ipv4));
        assert!(is_loopback_bind(&ipv6));
        assert!(!is_loopback_bind(&wildcard));
        assert!(!is_loopback_bind(&public));
    }
}
