use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub fn capture(
    command: Command,
    timeout: Duration,
    max_bytes: u64,
) -> Option<(ExitStatus, String)> {
    capture_raw(command, timeout, max_bytes)
        .map(|(status, output)| (status, output.trim().to_owned()))
}

pub fn capture_raw(
    command: Command,
    timeout: Duration,
    max_bytes: u64,
) -> Option<(ExitStatus, String)> {
    capture_command(command, None, timeout, max_bytes, false)
}

pub fn capture_with_input(
    command: Command,
    input: Vec<u8>,
    timeout: Duration,
    max_bytes: u64,
) -> Option<(ExitStatus, String)> {
    capture_command(command, Some(input), timeout, max_bytes, false)
        .map(|(status, output)| (status, output.trim().to_owned()))
}

pub(crate) fn capture_interactive(
    command: Command,
    input: Vec<u8>,
    timeout: Duration,
    max_bytes: u64,
) -> Option<(ExitStatus, String)> {
    capture_command(command, Some(input), timeout, max_bytes, true)
}

fn capture_command(
    mut command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    max_bytes: u64,
    interactive: bool,
) -> Option<(ExitStatus, String)> {
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(if interactive {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()
        .ok()?;
    let (written, input_result) = mpsc::channel();
    if let Some(input) = input {
        let mut stdin = child.stdin.take().expect("piped stdin");
        if std::thread::Builder::new()
            .spawn(move || {
                let result = stdin.write_all(&input);
                let _ = written.send(
                    result.is_ok()
                        || interactive
                            && result
                                .is_err_and(|error| error.kind() == std::io::ErrorKind::BrokenPipe),
                );
            })
            .is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    } else {
        let _ = written.send(true);
    }
    let stdout = child.stdout.take().expect("piped stdout");
    let (sender, receiver) = mpsc::channel();
    let reader = std::thread::Builder::new().spawn(move || {
        let mut output = String::new();
        let result = stdout
            .take(max_bytes + 1)
            .read_to_string(&mut output)
            .ok()
            .filter(|&length| length as u64 <= max_bytes)
            .map(|_| output);
        let _ = sender.send(result);
    });
    let deadline = Instant::now() + timeout;
    if reader.is_ok() {
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !input_result
                        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                        .ok()?
                    {
                        return None;
                    }
                    let output = receiver
                        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                        .ok()??;
                    return Some((status, output));
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => break,
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}
