use std::{
    io,
    os::unix::process::ExitStatusExt,
    process::Stdio,
    time::{Duration, Instant},
};

use nix::{
    errno::Errno,
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    task::JoinHandle,
    time::timeout,
};

use crate::protocol::{
    CommandResult, DEFAULT_COMMAND_TIMEOUT_MS, DEFAULT_OUTPUT_BYTES, ExecCommandArgs,
};

const DEFAULT_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const TERMINATION_GRACE: Duration = Duration::from_secs(2);
const OUTPUT_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

struct CapturedOutput {
    text: String,
    truncated: bool,
}

/// Owns the command's process group for the full lifetime of the request.
///
/// Dropping an MCP request future must not leave a root shell or its ordinary
/// child processes running in the background. The group is also cleaned up
/// when a synchronous command exits after launching background children.
struct ProcessGroupGuard {
    process_group: Pid,
}

impl ProcessGroupGuard {
    fn new(process_group: Pid) -> Self {
        Self { process_group }
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        signal_process_group(self.process_group, Signal::SIGKILL);
    }
}

async fn read_limited<R>(mut reader: R, limit: usize) -> io::Result<CapturedOutput>
where
    R: AsyncRead + Unpin,
{
    let mut captured = Vec::with_capacity(limit.min(8 * 1024));
    let mut buffer = [0_u8; 8 * 1024];
    let mut truncated = false;

    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }

        let remaining = limit.saturating_sub(captured.len());
        let retained = read.min(remaining);
        captured.extend_from_slice(&buffer[..retained]);
        if retained < read {
            truncated = true;
        }
    }

    Ok(CapturedOutput {
        text: String::from_utf8_lossy(&captured).into_owned(),
        truncated,
    })
}

fn signal_process_group(process_group: Pid, signal: Signal) {
    if let Err(error) = killpg(process_group, signal)
        && error != Errno::ESRCH
    {
        tracing::warn!(
            process_group = process_group.as_raw(),
            ?signal,
            %error,
            "failed to signal command process group"
        );
    }
}

fn join_error(error: &tokio::task::JoinError) -> io::Error {
    io::Error::other(format!("command output reader failed: {error}"))
}

async fn join_output_readers(
    stdout_task: &mut JoinHandle<io::Result<CapturedOutput>>,
    stderr_task: &mut JoinHandle<io::Result<CapturedOutput>>,
) -> io::Result<(CapturedOutput, CapturedOutput)> {
    let stdout = (&mut *stdout_task)
        .await
        .map_err(|error| join_error(&error))??;
    let stderr = (&mut *stderr_task)
        .await
        .map_err(|error| join_error(&error))??;
    Ok((stdout, stderr))
}

pub async fn execute(args: ExecCommandArgs) -> io::Result<CommandResult> {
    let started_at = Instant::now();
    let timeout_duration =
        Duration::from_millis(args.timeout_ms.unwrap_or(DEFAULT_COMMAND_TIMEOUT_MS));
    let output_limit = args.max_output_bytes.unwrap_or(DEFAULT_OUTPUT_BYTES);

    let mut command = Command::new("/bin/bash");
    command
        .arg("-c")
        .arg(&args.command)
        .env_clear()
        .env("PATH", DEFAULT_PATH)
        .env("HOME", "/root")
        .env("LANG", "C.UTF-8")
        .envs(&args.environment)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .process_group(0);

    if let Some(directory) = &args.working_directory {
        command.current_dir(directory);
    }

    let mut child = command.spawn()?;
    let raw_pid = child
        .id()
        .ok_or_else(|| io::Error::other("spawned command did not expose a process ID"))?;
    let process_group_id = i32::try_from(raw_pid)
        .map_err(|_| io::Error::other("child process ID does not fit a Linux PID"))?;
    let process_group = Pid::from_raw(process_group_id);
    let _process_group_guard = ProcessGroupGuard::new(process_group);

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("command stdout pipe was not created"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("command stderr pipe was not created"))?;
    let mut stdout_task = tokio::spawn(read_limited(stdout, output_limit));
    let mut stderr_task = tokio::spawn(read_limited(stderr, output_limit));

    let (exit_status, timed_out) = if let Ok(status) = timeout(timeout_duration, child.wait()).await
    {
        (status?, false)
    } else {
        signal_process_group(process_group, Signal::SIGTERM);
        if let Ok(status) = timeout(TERMINATION_GRACE, child.wait()).await {
            (status?, true)
        } else {
            signal_process_group(process_group, Signal::SIGKILL);
            (child.wait().await?, true)
        }
    };

    let captured = if let Ok(result) = timeout(
        OUTPUT_DRAIN_TIMEOUT,
        join_output_readers(&mut stdout_task, &mut stderr_task),
    )
    .await
    {
        result?
    } else {
        // A shell that backgrounds a process can exit while that process
        // still holds the inherited pipes. Stop the remaining group so
        // this synchronous request does not leak an untracked process.
        signal_process_group(process_group, Signal::SIGTERM);
        tokio::time::sleep(Duration::from_millis(200)).await;
        signal_process_group(process_group, Signal::SIGKILL);
        join_output_readers(&mut stdout_task, &mut stderr_task).await?
    };

    let duration_ms = u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(CommandResult {
        exit_code: exit_status.code(),
        termination_signal: exit_status.signal(),
        timed_out,
        stdout: captured.0.text,
        stderr: captured.1.text,
        stdout_truncated: captured.0.truncated,
        stderr_truncated: captured.1.truncated,
        duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::Path,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use crate::protocol::ExecCommandArgs;

    use super::execute;

    fn args(command: &str) -> ExecCommandArgs {
        ExecCommandArgs {
            command: command.to_owned(),
            working_directory: None,
            environment: BTreeMap::default(),
            timeout_ms: None,
            max_output_bytes: None,
        }
    }

    fn process_is_running(pid: u32) -> bool {
        let stat_path = format!("/proc/{pid}/stat");
        let Ok(stat) = fs::read_to_string(stat_path) else {
            return false;
        };
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            return false;
        };
        let Some(state) = fields.split_whitespace().next() else {
            return false;
        };

        !matches!(state, "Z" | "X")
    }

    #[tokio::test]
    async fn executes_command_and_preserves_nonzero_exit_code() {
        let result = execute(args("printf 'executor-ok'; exit 7")).await.unwrap();

        assert_eq!(result.stdout, "executor-ok");
        assert_eq!(result.exit_code, Some(7));
        assert!(!result.timed_out);
    }

    #[tokio::test]
    async fn captures_output_with_a_strict_limit() {
        let mut request = args("printf '0123456789'");
        request.max_output_bytes = Some(5);

        let result = execute(request).await.unwrap();

        assert_eq!(result.stdout, "01234");
        assert!(result.stdout_truncated);
    }

    #[tokio::test]
    async fn timeout_terminates_the_command_process_group() {
        let mut request = args("sleep 10");
        request.timeout_ms = Some(100);

        let result = execute(request).await.unwrap();

        assert!(result.timed_out);
        assert!(result.duration_ms < 5_000);
    }

    #[tokio::test]
    async fn cancellation_terminates_the_command_process_group() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let pid_file = std::env::temp_dir().join(format!(
            "orvex-executor-cancel-{}-{nonce}.pid",
            std::process::id()
        ));
        let command = format!("sleep 30 & echo $! > {}; wait", pid_file.display());
        let task = tokio::spawn(execute(args(&command)));

        tokio::time::timeout(Duration::from_secs(3), async {
            while !Path::new(&pid_file).exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the child process should publish its PID");

        let child_pid = fs::read_to_string(&pid_file)
            .expect("the child PID file should be readable")
            .trim()
            .parse::<u32>()
            .expect("the child PID should be numeric");

        task.abort();
        assert!(
            task.await
                .expect_err("cancelled executor task should fail to join")
                .is_cancelled()
        );

        let child_stopped = tokio::time::timeout(Duration::from_secs(3), async {
            while process_is_running(child_pid) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .is_ok();
        let _ = fs::remove_file(&pid_file);

        assert!(
            child_stopped,
            "cancelling the request must stop its child process group"
        );
    }

    #[tokio::test]
    async fn applies_an_explicit_working_directory_and_environment() {
        let mut request = args("printf '%s:%s' \"$PWD\" \"$ORVEX_EXECUTOR_TEST\"");
        request.working_directory = Some("/tmp".to_owned());
        request
            .environment
            .insert("ORVEX_EXECUTOR_TEST".to_owned(), "configured".to_owned());

        let result = execute(request).await.unwrap();

        assert_eq!(result.stdout, "/tmp:configured");
    }
}
