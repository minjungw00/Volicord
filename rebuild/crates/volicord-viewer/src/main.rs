use std::{
    env,
    ffi::OsString,
    io::{self, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
use volicord_context::ProjectId;
use volicord_operations::{LocalOperations, RuntimeLayout};
use volicord_viewer::{ViewerAdapter, ViewerLocale, ViewerRequest, ViewerServer, ViewerView};

fn main() {
    if env::args_os().skip(1).collect::<Vec<_>>() == [OsString::from("--local-layout-worker")] {
        std::process::exit(volicord_viewer::run_layout_worker());
    }
    if let Err(error) = run(env::args_os().skip(1).collect()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run(args: Vec<OsString>) -> Result<(), String> {
    let mut runtime = None;
    let mut project = None;
    let mut guarded = None;
    let mut bind = "127.0.0.1:3219".to_owned();
    let mut bind_was_requested = false;
    let mut snapshot = None;
    let mut locale = ViewerLocale::English;
    let mut view = ViewerView::Overview;
    let mut view_was_requested = false;
    let mut language = "en".to_owned();
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].to_string_lossy();
        let next = |position: usize| {
            args.get(position)
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| format!("missing value after {argument}"))
        };
        match argument.as_ref() {
            "--runtime" => runtime = Some(PathBuf::from(next(index + 1)?)),
            "--project" => project = Some(parse_project(&next(index + 1)?)?),
            "--bind" => {
                bind = next(index + 1)?;
                bind_was_requested = true;
            }
            "--guarded" => guarded = Some(parse_project(&next(index + 1)?)?),
            "--snapshot" => snapshot = Some(PathBuf::from(next(index + 1)?)),
            "--locale" => {
                locale = match next(index + 1)?.as_str() {
                    "ko" => ViewerLocale::Korean,
                    "en" => ViewerLocale::English,
                    other => return Err(format!("unsupported fixed locale: {other}")),
                }
            }
            "--view" => {
                view = ViewerView::named(&next(index + 1)?).map_err(|e| e.to_string())?;
                view_was_requested = true;
            }
            "--language" => language = next(index + 1)?,
            _ => return Err(format!("unknown argument: {argument}")),
        }
        index += 2;
    }
    let project = project.ok_or_else(|| "--project is required".to_owned())?;
    let layout = match runtime {
        Some(path) => RuntimeLayout::new(path).map_err(|error| error.to_string())?,
        None => RuntimeLayout::from_environment().map_err(|error| error.to_string())?,
    };
    let adapter = ViewerAdapter::new(LocalOperations::new(layout));
    if let Some(destination) = snapshot {
        if view_was_requested || guarded.is_some() {
            return Err("--view/--guarded cannot be combined with whole-snapshot export".into());
        }
        if bind_was_requested {
            return Err("--bind cannot be combined with --snapshot".into());
        }
        if !destination.is_absolute() {
            return Err("the Viewer snapshot destination must be absolute".into());
        }
        let outcome = adapter
            .export_snapshot(
                &ViewerRequest {
                    project_id: project,
                    locale,
                    view,
                    requested_language: language,
                    guarded_request: None,
                },
                &destination,
            )
            .map_err(|error| format!("cannot export Viewer snapshot: {error}"))?;
        eprintln!(
            "Volicord Viewer snapshot: {} ({} bytes; {})",
            outcome.destination.display(),
            outcome.bytes,
            outcome.durability
        );
        return Ok(());
    }

    let bind_address = bind
        .parse::<SocketAddr>()
        .map_err(|error| format!("invalid viewer bind address {bind}: {error}"))?;
    if !bind_address.ip().is_loopback() {
        return Err("the local viewer binds only to a loopback address".into());
    }
    let listener = TcpListener::bind(bind_address)
        .map_err(|error| format!("cannot bind {bind_address}: {error}"))?;
    let authority = listener
        .local_addr()
        .map_err(|error| format!("cannot identify bound viewer authority: {error}"))?;
    let server = ViewerServer::new(adapter, project, locale, view, language, authority)
        .map_err(|error| error.to_string())?;
    let path = guarded
        .map(|id| format!("/guarded/{id}"))
        .unwrap_or_else(|| "/".into());
    eprintln!("Volicord local viewer: http://{authority}{path}");
    serve_listener(listener, server)
}

const CONNECTION_WORKERS: usize = 4;
const WAITING_CONNECTIONS: usize = 8;
const CONNECTION_DEADLINE: Duration = Duration::from_secs(30);
const SOCKET_IDLE_LIMIT: Duration = Duration::from_secs(5);

fn serve_listener(listener: TcpListener, server: ViewerServer) -> Result<(), String> {
    let (queue, waiting) = mpsc::sync_channel::<(TcpStream, Instant)>(WAITING_CONNECTIONS);
    let waiting = Arc::new(Mutex::new(waiting));
    for index in 0..CONNECTION_WORKERS {
        let server = server.worker();
        let waiting = Arc::clone(&waiting);
        std::thread::Builder::new()
            .name(format!("viewer-connection-{index}"))
            .spawn(move || loop {
                let connection = match waiting.lock() {
                    Ok(waiting) => waiting.recv(),
                    Err(_) => return,
                };
                let Ok((stream, deadline)) = connection else {
                    return;
                };
                if let Err(error) = serve_stream(&server, stream, deadline) {
                    let _ = writeln!(std::io::stderr().lock(), "viewer request failed: {error}");
                }
            })
            .map_err(|error| format!("cannot start Viewer connection worker: {error}"))?;
    }
    for stream in listener.incoming() {
        let stream = stream.map_err(|error| format!("viewer connection failed: {error}"))?;
        match queue.try_send((stream, Instant::now() + CONNECTION_DEADLINE)) {
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
            Err(mpsc::TrySendError::Disconnected(_)) => {
                return Err("Viewer connection workers are unavailable".into());
            }
        }
    }
    Ok(())
}

struct DeadlineStream {
    stream: TcpStream,
    deadline: Instant,
}

impl DeadlineStream {
    fn remaining(&self) -> io::Result<Option<Duration>> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Viewer connection deadline exceeded",
            ));
        }
        Ok(Some(remaining.min(SOCKET_IDLE_LIMIT)))
    }
}

impl Read for DeadlineStream {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(self.remaining()?)?;
        self.stream.read(bytes)
    }
}

impl Write for DeadlineStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(self.remaining()?)?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.remaining()?;
        self.stream.flush()
    }
}

fn serve_stream(server: &ViewerServer, stream: TcpStream, deadline: Instant) -> Result<(), String> {
    let response = stream
        .try_clone()
        .map_err(|error| format!("cannot prepare Viewer response stream: {error}"))?;
    let closer = stream
        .try_clone()
        .map_err(|error| format!("cannot track Viewer connection deadline: {error}"))?;
    std::thread::scope(|scope| {
        let (finished, completion) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .spawn_scoped(scope, move || {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if completion.recv_timeout(remaining) == Err(mpsc::RecvTimeoutError::Timeout) {
                    let _ = closer.shutdown(Shutdown::Both);
                }
            })
            .map_err(|error| format!("cannot supervise Viewer connection deadline: {error}"))?;
        let mut reader = BufReader::new(DeadlineStream { stream, deadline });
        let mut writer = DeadlineStream {
            stream: response,
            deadline,
        };
        let result = server
            .serve_connection(&mut reader, &mut writer)
            .map_err(|error| error.to_string());
        drop(finished);
        result
    })
}

fn parse_project(value: &str) -> Result<ProjectId, String> {
    volicord_context::decode_hex_identity(value)
        .map(ProjectId::from_bytes)
        .map_err(|error| format!("Project ID: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_budget_includes_time_waiting_for_request_data(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let home = tempfile::tempdir()?;
        let layout = RuntimeLayout::new(home.path().join("runtime"))?;
        let operations = LocalOperations::new(layout);
        let project = operations
            .initialize_project("Deadline test", None)?
            .project
            .id;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let authority = listener.local_addr()?;
        let server = ViewerServer::new(
            ViewerAdapter::new(operations),
            project,
            ViewerLocale::English,
            ViewerView::Overview,
            "en".into(),
            authority,
        )?;
        let mut client = TcpStream::connect(authority)?;
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        let (connection, _) = listener.accept()?;
        let deadline = Instant::now() + Duration::from_millis(100);
        std::thread::scope(|scope| -> io::Result<()> {
            scope.spawn(move || serve_stream(&server, connection, deadline));
            let mut response = String::new();
            client.read_to_string(&mut response)?;
            assert!(!response.contains("200 OK"));
            Ok(())
        })?;
        Ok(())
    }
}
