use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::{fd::AsFd, unix::process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;

#[cfg(target_os = "linux")]
use rustix::{
    fs::{fcntl_getfl, fcntl_setfl, OFlags},
    io::Errno,
    process::{kill_process_group, test_kill_process_group, Pid, Signal},
};

const POLL_INTERVAL: Duration = Duration::from_millis(2);
const READ_CHUNK: usize = 16 * 1024;
const READS_PER_POLL: usize = 4;
const MAX_STDIN_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct CancellationFlag(Arc<AtomicBool>);

impl CancellationFlag {
    pub fn request(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStopTrigger {
    Timeout,
    Cancellation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessTermination {
    ExitCode(i32),
    Signal(i32),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessTreeCleanup {
    NotRequired,
    Confirmed,
    Incomplete { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStreamCompleteness {
    Complete,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessStreamArtifact {
    path: PathBuf,
    bytes: u64,
    completeness: ProcessStreamCompleteness,
}

impl ProcessStreamArtifact {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub const fn completeness(&self) -> ProcessStreamCompleteness {
        self.completeness
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessCompletion {
    Exited(ProcessTermination),
    ObservationFailed {
        termination: ProcessTermination,
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessObservation {
    completion: ProcessCompletion,
    stop_trigger: Option<ProcessStopTrigger>,
    cleanup: ProcessTreeCleanup,
    stdout: ProcessStreamArtifact,
    stderr: ProcessStreamArtifact,
    duration: Duration,
}

impl ProcessObservation {
    pub fn completion(&self) -> &ProcessCompletion {
        &self.completion
    }

    pub const fn stop_trigger(&self) -> Option<ProcessStopTrigger> {
        self.stop_trigger
    }

    pub fn cleanup(&self) -> &ProcessTreeCleanup {
        &self.cleanup
    }

    pub const fn stdout(&self) -> &ProcessStreamArtifact {
        &self.stdout
    }

    pub const fn stderr(&self) -> &ProcessStreamArtifact {
        &self.stderr
    }

    pub const fn duration(&self) -> Duration {
        self.duration
    }

    pub fn succeeded(&self) -> bool {
        self.stop_trigger.is_none()
            && matches!(
                self.completion,
                ProcessCompletion::Exited(ProcessTermination::ExitCode(0))
            )
            && self.stdout.completeness == ProcessStreamCompleteness::Complete
            && self.stderr.completeness == ProcessStreamCompleteness::Complete
            && self.cleanup == ProcessTreeCleanup::NotRequired
    }
}

#[derive(Debug)]
pub struct ProcessStartError {
    detail: String,
    duration: Duration,
    spawn_error_kind: Option<io::ErrorKind>,
}

impl ProcessStartError {
    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub const fn duration(&self) -> Duration {
        self.duration
    }

    pub const fn spawn_error_kind(&self) -> Option<io::ErrorKind> {
        self.spawn_error_kind
    }
}

impl std::fmt::Display for ProcessStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for ProcessStartError {}

pub struct ProcessRequest {
    program: OsString,
    arguments: Vec<OsString>,
    environment: BTreeMap<OsString, Option<OsString>>,
    current_dir: Option<PathBuf>,
    stdout_path: PathBuf,
    stderr_path: PathBuf,
    timeout: Duration,
    cleanup_timeout: Duration,
    cancellation: CancellationFlag,
    stdin: Option<Vec<u8>>,
}

impl ProcessRequest {
    pub fn new(
        program: impl AsRef<OsStr>,
        stdout_path: impl Into<PathBuf>,
        stderr_path: impl Into<PathBuf>,
        timeout: Duration,
        cleanup_timeout: Duration,
    ) -> Self {
        Self {
            program: program.as_ref().to_owned(),
            arguments: Vec::new(),
            environment: BTreeMap::new(),
            current_dir: None,
            stdout_path: stdout_path.into(),
            stderr_path: stderr_path.into(),
            timeout,
            cleanup_timeout,
            cancellation: CancellationFlag::default(),
            stdin: None,
        }
    }

    pub fn arg(mut self, argument: impl AsRef<OsStr>) -> Self {
        self.arguments.push(argument.as_ref().to_owned());
        self
    }

    pub fn args<I, S>(mut self, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.arguments
            .extend(arguments.into_iter().map(|value| value.as_ref().to_owned()));
        self
    }

    pub fn current_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(path.into());
        self
    }

    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
        self.environment
            .insert(key.as_ref().to_owned(), Some(value.as_ref().to_owned()));
        self
    }

    pub fn env_remove(mut self, key: impl AsRef<OsStr>) -> Self {
        self.environment.insert(key.as_ref().to_owned(), None);
        self
    }

    pub fn cancellation(mut self, cancellation: CancellationFlag) -> Self {
        self.cancellation = cancellation;
        self
    }

    /// Supplies bounded in-memory stdin without placing request content in the
    /// child argv or a maintained process artifact.
    pub fn stdin_bytes(mut self, stdin: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(stdin.into());
        self
    }

    pub fn run(self) -> Result<ProcessObservation, ProcessStartError> {
        run_request(self)
    }
}

fn start_error(started: Instant, detail: impl Into<String>) -> ProcessStartError {
    ProcessStartError {
        detail: detail.into(),
        duration: started.elapsed(),
        spawn_error_kind: None,
    }
}

fn create_artifact(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(target_os = "linux")]
    options.mode(0o600);
    options.open(path)
}

#[cfg(not(target_os = "linux"))]
fn run_request(_request: ProcessRequest) -> Result<ProcessObservation, ProcessStartError> {
    Err(ProcessStartError {
        detail: "local process observation is supported only on Linux".to_owned(),
        duration: Duration::ZERO,
        spawn_error_kind: None,
    })
}

#[cfg(target_os = "linux")]
fn run_request(request: ProcessRequest) -> Result<ProcessObservation, ProcessStartError> {
    let started = Instant::now();
    if request
        .stdin
        .as_ref()
        .is_some_and(|input| input.len() > MAX_STDIN_BYTES)
    {
        return Err(start_error(
            started,
            format!("stdin exceeds the bounded {MAX_STDIN_BYTES} byte limit"),
        ));
    }
    if request.stdout_path == request.stderr_path {
        return Err(start_error(
            started,
            "stdout and stderr artifact paths must differ",
        ));
    }
    let stdout_file = create_artifact(&request.stdout_path)
        .map_err(|error| start_error(started, format!("cannot create stdout artifact: {error}")))?;
    let stderr_file = create_artifact(&request.stderr_path)
        .map_err(|error| start_error(started, format!("cannot create stderr artifact: {error}")))?;
    let mut command = Command::new(&request.program);
    command
        .args(&request.arguments)
        .stdin(if request.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(directory) = &request.current_dir {
        command.current_dir(directory);
    }
    for (key, value) in request.environment {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    command.process_group(0);
    let mut child = command.spawn().map_err(|error| ProcessStartError {
        detail: format!("cannot spawn child process: {error}"),
        duration: started.elapsed(),
        spawn_error_kind: Some(error.kind()),
    })?;
    let raw_pid = match i32::try_from(child.id()) {
        Ok(pid) => pid,
        Err(_) => {
            abort_started_child(&mut child, None);
            return Err(start_error(
                started,
                "child process ID is outside the Linux PID range",
            ));
        }
    };
    let pid = match Pid::from_raw(raw_pid) {
        Some(pid) => pid,
        None => {
            abort_started_child(&mut child, None);
            return Err(start_error(started, "child process ID is unavailable"));
        }
    };
    let mut stdin = match request.stdin.as_ref().filter(|input| !input.is_empty()) {
        Some(_) => match child.stdin.take() {
            Some(stdin) => {
                if let Err(error) = configure_nonblocking(&stdin) {
                    abort_started_child(&mut child, Some(pid));
                    return Err(start_error(
                        started,
                        format!("cannot configure stdin pipe: {error}"),
                    ));
                }
                Some(stdin)
            }
            None => {
                abort_started_child(&mut child, Some(pid));
                return Err(start_error(started, "child stdin pipe is unavailable"));
            }
        },
        None => {
            drop(child.stdin.take());
            None
        }
    };
    let input = request.stdin.as_deref().unwrap_or_default();
    let mut input_written = 0;
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            abort_started_child(&mut child, Some(pid));
            return Err(start_error(started, "child stdout pipe is unavailable"));
        }
    };
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            abort_started_child(&mut child, Some(pid));
            return Err(start_error(started, "child stderr pipe is unavailable"));
        }
    };
    if let Err(error) = configure_nonblocking(&stdout) {
        abort_started_child(&mut child, Some(pid));
        return Err(start_error(
            started,
            format!("cannot configure stdout pipe: {error}"),
        ));
    }
    if let Err(error) = configure_nonblocking(&stderr) {
        abort_started_child(&mut child, Some(pid));
        return Err(start_error(
            started,
            format!("cannot configure stderr pipe: {error}"),
        ));
    }

    let lifecycle_deadline = started.checked_add(request.timeout).unwrap_or(started);
    let mut cleanup_deadline = None;
    let mut stop_trigger = None;
    let mut status = None;
    let mut stdout = StreamCapture::new(stdout, stdout_file, request.stdout_path);
    let mut stderr = StreamCapture::new(stderr, stderr_file, request.stderr_path);
    let mut cleanup_requested = false;
    let mut signal_delivered = false;
    let mut group_absent = false;
    let mut cleanup_issue = None;
    let mut observation_issue = None;

    loop {
        let before = (input_written, stdout.bytes, stderr.bytes);
        if let Err(error) = stdout.drain() {
            observation_issue.get_or_insert_with(|| format!("stdout observation failed: {error}"));
        }
        if let Err(error) = stderr.drain() {
            observation_issue.get_or_insert_with(|| format!("stderr observation failed: {error}"));
        }
        if status.is_none() {
            match child.try_wait() {
                Ok(value) => status = value,
                Err(error) => {
                    observation_issue
                        .get_or_insert_with(|| format!("child status observation failed: {error}"));
                }
            };
        }

        if stop_trigger.is_none() && status.is_none() {
            let trigger = if request.cancellation.is_requested() {
                Some(ProcessStopTrigger::Cancellation)
            } else if Instant::now() >= lifecycle_deadline {
                Some(ProcessStopTrigger::Timeout)
            } else {
                None
            };
            if let Some(trigger) = trigger {
                stop_trigger = Some(trigger);
                cleanup_deadline = Some(
                    Instant::now()
                        .checked_add(request.cleanup_timeout)
                        .unwrap_or_else(Instant::now),
                );
            }
        }
        if stop_trigger.is_none() && status.is_none() {
            if let Some(pipe) = stdin.as_mut() {
                let end = (input_written + READ_CHUNK).min(input.len());
                match pipe.write(&input[input_written..end]) {
                    Ok(count) => input_written += count,
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(error) => {
                        observation_issue
                            .get_or_insert_with(|| format!("stdin delivery failed: {error}"));
                        stdin = None;
                    }
                }
                if input_written == input.len() {
                    stdin = None;
                }
            }
        }
        if (stop_trigger.is_some() || status.is_some()) && !cleanup_requested {
            cleanup_requested = true;
            stdin = None;
            cleanup_deadline.get_or_insert_with(|| {
                Instant::now()
                    .checked_add(request.cleanup_timeout)
                    .unwrap_or_else(Instant::now)
            });
            match kill_process_group(pid, Signal::KILL) {
                Ok(()) => signal_delivered = true,
                Err(Errno::SRCH) => {}
                Err(error) => {
                    cleanup_issue = Some(format!("process-group termination failed: {error}"))
                }
            }
        }
        if status.is_some() && !stdout.is_open() && !stderr.is_open() {
            group_absent = matches!(test_kill_process_group(pid), Err(Errno::SRCH));
            if group_absent || cleanup_issue.is_some() {
                break;
            }
        }
        if let Some(deadline) = cleanup_deadline {
            if Instant::now() >= deadline {
                break;
            }
        }
        if before == (input_written, stdout.bytes, stderr.bytes) {
            thread::sleep(POLL_INTERVAL);
        }
    }

    if status.is_none() {
        status = child.try_wait().ok().flatten();
    }
    if input_written != input.len() {
        observation_issue.get_or_insert_with(|| {
            format!(
                "stdin delivery ended after {input_written} of {} bytes",
                input.len()
            )
        });
    }
    group_absent |= matches!(test_kill_process_group(pid), Err(Errno::SRCH));
    if let Err(error) = stdout.sync() {
        observation_issue
            .get_or_insert_with(|| format!("stdout artifact synchronization failed: {error}"));
    }
    if let Err(error) = stderr.sync() {
        observation_issue
            .get_or_insert_with(|| format!("stderr artifact synchronization failed: {error}"));
    }
    let termination = status
        .map(termination)
        .unwrap_or(ProcessTermination::Unknown);
    let cleanup = if cleanup_issue.is_some() || !group_absent || status.is_none() {
        ProcessTreeCleanup::Incomplete {
            detail: cleanup_issue.unwrap_or_else(|| {
                "process-tree termination was not confirmed before the cleanup deadline".to_owned()
            }),
        }
    } else if signal_delivered
        || stop_trigger.is_some()
        || matches!(termination, ProcessTermination::Signal(_))
    {
        ProcessTreeCleanup::Confirmed
    } else {
        ProcessTreeCleanup::NotRequired
    };
    let completion = match observation_issue {
        Some(detail) => ProcessCompletion::ObservationFailed {
            termination,
            detail,
        },
        None => ProcessCompletion::Exited(termination),
    };
    Ok(ProcessObservation {
        completion,
        stop_trigger,
        cleanup,
        stdout: stdout.into_artifact(),
        stderr: stderr.into_artifact(),
        duration: started.elapsed(),
    })
}

#[cfg(target_os = "linux")]
fn abort_started_child(child: &mut std::process::Child, pid: Option<Pid>) {
    if let Some(pid) = pid {
        let _ = kill_process_group(pid, Signal::KILL);
    } else {
        let _ = child.kill();
    }
    let _ = child.wait();
}

#[cfg(target_os = "linux")]
fn configure_nonblocking(pipe: impl AsFd) -> io::Result<()> {
    let flags = fcntl_getfl(&pipe).map_err(io::Error::from)?;
    fcntl_setfl(pipe, flags | OFlags::NONBLOCK).map_err(io::Error::from)
}

#[derive(PartialEq, Eq)]
enum StreamState {
    Reading,
    Eof,
    Failed,
}

struct StreamCapture<R> {
    reader: Option<R>,
    file: File,
    path: PathBuf,
    bytes: u64,
    state: StreamState,
}

impl<R: Read> StreamCapture<R> {
    fn new(reader: R, file: File, path: PathBuf) -> Self {
        Self {
            reader: Some(reader),
            file,
            path,
            bytes: 0,
            state: StreamState::Reading,
        }
    }

    fn is_open(&self) -> bool {
        self.state == StreamState::Reading
    }

    fn drain(&mut self) -> io::Result<()> {
        let Some(reader) = self.reader.as_mut() else {
            return Ok(());
        };
        let mut buffer = [0_u8; READ_CHUNK];
        for _ in 0..READS_PER_POLL {
            match reader.read(&mut buffer) {
                Ok(0) => {
                    self.state = StreamState::Eof;
                    self.reader = None;
                    return Ok(());
                }
                Ok(count) => {
                    if let Err(error) = self.file.write_all(&buffer[..count]) {
                        if let Ok(metadata) = self.file.metadata() {
                            self.bytes = metadata.len();
                        }
                        return self.fail(error);
                    }
                    self.bytes = self.bytes.saturating_add(count as u64);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) => return self.fail(error),
            }
        }
        Ok(())
    }

    fn fail(&mut self, error: io::Error) -> io::Result<()> {
        self.state = StreamState::Failed;
        self.reader = None;
        Err(error)
    }

    fn sync(&mut self) -> io::Result<()> {
        if let Err(error) = self.file.flush().and_then(|()| self.file.sync_all()) {
            return self.fail(error);
        }
        Ok(())
    }

    fn into_artifact(self) -> ProcessStreamArtifact {
        ProcessStreamArtifact {
            path: self.path,
            bytes: self.bytes,
            completeness: if self.state == StreamState::Eof {
                ProcessStreamCompleteness::Complete
            } else {
                ProcessStreamCompleteness::Incomplete
            },
        }
    }
}

fn termination(status: ExitStatus) -> ProcessTermination {
    use std::os::unix::process::ExitStatusExt;
    if let Some(code) = status.code() {
        ProcessTermination::ExitCode(code)
    } else if let Some(signal) = status.signal() {
        ProcessTermination::Signal(signal)
    } else {
        ProcessTermination::Unknown
    }
}
