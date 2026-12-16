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

fn join_error(error: tokio::task::JoinError) -> io::Error {
    io::Error::other(format!("command output reader failed: {error}"))
}

async fn join_output_readers(
    stdout_task: &mut JoinHandle<io::Result<CapturedOutput>>,
    stderr_task: &mut JoinHandle<io::Result<CapturedOutput>>,
) -> io::Result<(CapturedOutput, CapturedOutput)> {
    let stdout = (&mut *stdout_task).await.map_err(join_error)??;
    let stderr = (&mut *stderr_task).await.map_err(join_error)??;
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

    let (exit_status, timed_out) = match timeout(timeout_duration, child.wait()).await {
        Ok(status) => (status?, false),
        Err(_) => {
            signal_process_group(process_group, Signal::SIGTERM);
            match timeout(TERMINATION_GRACE, child.wait()).await {
                Ok(status) => (status?, true),
                Err(_) => {
                    signal_process_group(process_group, Signal::SIGKILL);
                    (child.wait().await?, true)
                }
            }
        }
    };

    let captured = match timeout(
        OUTPUT_DRAIN_TIMEOUT,
        join_output_readers(&mut stdout_task, &mut stderr_task),
    )
    .await
    {
        Ok(result) => result?,
        Err(_) => {
            // A shell that backgrounds a process can exit while that process
            // still holds the inherited pipes. Stop the remaining group so
            // this synchronous request does not leak an untracked process.
            signal_process_group(process_group, Signal::SIGTERM);
            tokio::time::sleep(Duration::from_millis(200)).await;
            signal_process_group(process_group, Signal::SIGKILL);
            join_output_readers(&mut stdout_task, &mut stderr_task).await?
        }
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
    use crate::protocol::ExecCommandArgs;

    use super::execute;

    fn args(command: &str) -> ExecCommandArgs {
        ExecCommandArgs {
            command: command.to_owned(),
            working_directory: None,
            environment: Default::default(),
            timeout_ms: None,
            max_output_bytes: None,
        }
    }

    #[tokio::test]
    async fn executes_command_and_preserves_nonzero_exit_code() {
        let result = execute(args("printf 'executor-ok'; exit 7"))
            .await
            .unwrap();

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
