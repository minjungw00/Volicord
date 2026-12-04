use std::io::Cursor;
use tempfile::tempdir;
use volicord_context::{Clock, Principal, PrincipalKind, ProjectId, SystemClock, TimestampMicros};
use volicord_operations::{
    ConfirmationDecision, GuardedEffectCategory, GuardedEffectDraft, GuardedRisk, GuardedStore,
    LocalOperations, RequestingProvenance, RuntimeLayout,
};
use volicord_viewer::{ViewerAdapter, ViewerLocale, ViewerServer, ViewerView};

const AUTHORITY: &str = "127.0.0.1:3219";

fn setup() -> (tempfile::TempDir, ViewerServer, ProjectId) {
    let temporary = tempdir().expect("temporary directory");
    let repository = temporary.path().join("repository");
    std::fs::create_dir(&repository).expect("repository");
    let operations = LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("runtime layout"),
    );
    let project = operations
        .initialize_project("HTTP Viewer", Some(&repository))
        .expect("initialize Project")
        .project
        .id;
    operations
        .record_user_source(
            project,
            "test-host".into(),
            "test-session".into(),
            "Viewer mutation fixture".into(),
        )
        .expect("fixture Source");
    let server = ViewerServer::new(
        ViewerAdapter::new(operations),
        project,
        ViewerLocale::English,
        ViewerView::Overview,
        "en".into(),
        AUTHORITY.parse().expect("viewer authority"),
    )
    .expect("viewer server");
    (temporary, server, project)
}

fn exchange(server: &ViewerServer, request: impl AsRef<[u8]>) -> String {
    let mut input = Cursor::new(request.as_ref().to_vec());
    let mut output = Vec::new();
    server
        .serve_connection(&mut input, &mut output)
        .expect("serve HTTP request");
    String::from_utf8(output).expect("UTF-8 response")
}

fn initial_document(target: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: {AUTHORITY}\r\nSec-Fetch-Site: none\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n\r\n")
}

#[test]
fn korean_reader_uses_an_origin_scoped_woff2() {
    let (_temporary, server, _) = setup();
    let page = exchange(&server, initial_document("/?locale=ko&language=ko"));
    assert!(page.contains("font-src 'self'"));
    let body = decode_chunks(page.as_bytes());
    assert!(body.contains("url('/reader-korean.woff2')"));
    assert!(!body.contains("data:font/woff2;base64,"));

    let mut input = Cursor::new(format!(
        "GET /reader-korean.woff2 HTTP/1.1\r\nHost: {AUTHORITY}\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Dest: font\r\n\r\n"
    ));
    let mut output = Vec::new();
    server
        .serve_connection(&mut input, &mut output)
        .expect("font response");
    assert!(output.starts_with(b"HTTP/1.1 200 OK\r\nContent-Type: font/woff2\r\n"));
    assert!(output.windows(8).any(|window| window == b"\r\n\r\nwOF2"));

    let forbidden = exchange(&server, format!(
        "GET /reader-korean.woff2 HTTP/1.1\r\nHost: {AUTHORITY}\r\nSec-Fetch-Site: cross-site\r\nSec-Fetch-Dest: font\r\n\r\n"
    ));
    assert!(forbidden.starts_with("HTTP/1.1 403 Forbidden"));
}

#[test]
fn oversized_catalogue_query_keeps_the_native_editor_and_rejects_the_search() {
    let (_temporary, server, project) = setup();
    let hangul = "%EA%B0%80".repeat(42);
    let prefix =
        format!("/?project={project}&view=work&locale=ko&language=ko&sort=name&state=paused");
    let at_limit = exchange(&server, initial_document(&format!("{prefix}&q={hangul}ab")));
    assert!(at_limit.starts_with("HTTP/1.1 200 OK"));
    assert!(decode_chunks(at_limit.as_bytes()).contains("data-catalogue-basis=\"sha256:"));

    let over_limit = format!("{hangul}%EA%B0%80");
    let response = exchange(
        &server,
        initial_document(&format!("{prefix}&q={over_limit}%22%3C")),
    );
    assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
    assert!(response.contains("Content-Type: text/html; charset=utf-8"));
    assert!(response.contains("검색어를 UTF-8 기준 128바이트 이하로 줄이세요."));
    assert!(response.contains(&format!("value=\"{}&quot;&lt;\"", "가".repeat(43))));
    assert!(response.contains("aria-invalid=\"true\" aria-errormessage=\"work-search-error\""));
    assert!(response.contains("name=\"state\" value=\"paused\""));
    assert!(response.contains("<option value=\"name\" selected>"));
    assert!(!response.contains("<div class=\"result-summary\""));
    assert!(!response.contains("data-catalogue-basis=\""));
    assert!(!response.contains("<meta name=\"volicord-observation\""));

    let invalid_sort = exchange(
        &server,
        initial_document(&format!("/?view=work&sort=invalid&q={over_limit}")),
    );
    assert!(invalid_sort.starts_with("HTTP/1.1 400 Bad Request"));
    assert!(invalid_sort.ends_with("unknown Work ordering\n"));
    let exact_work = "0".repeat(32);
    let invalid_work = exchange(
        &server,
        initial_document(&format!(
            "/?view=work&work={exact_work}&from=list&q={over_limit}"
        )),
    );
    assert!(invalid_work.starts_with("HTTP/1.1 400 Bad Request"));
    assert!(invalid_work.ends_with("invalid Work query\n"));
}

#[derive(Default)]
struct StreamingCapture {
    bytes: Vec<u8>,
    flushed: Vec<Vec<u8>>,
    fail_after_shell: bool,
}

impl std::io::Write for StreamingCapture {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.fail_after_shell && !self.flushed.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "test client disconnected",
            ));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.flushed.push(self.bytes.clone());
        Ok(())
    }
}

fn decode_chunks(response: &[u8]) -> String {
    let header_end = response
        .windows(4)
        .position(|s| s == b"\r\n\r\n")
        .expect("headers")
        + 4;
    let mut encoded = &response[header_end..];
    let mut body = Vec::new();
    loop {
        let end = encoded
            .windows(2)
            .position(|s| s == b"\r\n")
            .expect("chunk header");
        let size = usize::from_str_radix(std::str::from_utf8(&encoded[..end]).expect("hex"), 16)
            .expect("size");
        encoded = &encoded[end + 2..];
        if size == 0 {
            assert_eq!(encoded, b"\r\n");
            break;
        }
        body.extend_from_slice(&encoded[..size]);
        assert_eq!(&encoded[size..size + 2], b"\r\n");
        encoded = &encoded[size + 2..];
    }
    String::from_utf8(body).expect("complete UTF-8 chunks")
}

#[test]
fn document_shell_is_flushed_before_the_complete_body_with_one_pinned_script() {
    let (_temporary, server, project) = setup();
    let before = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("before");
    let mut output = StreamingCapture::default();
    server
        .serve_connection(
            &mut Cursor::new(initial_document("/?locale=ko&language=ko")),
            &mut output,
        )
        .expect("stream");
    assert!(output.flushed.len() >= 2);
    let prefix = std::str::from_utf8(&output.flushed[0]).expect("prefix");
    assert!(prefix.contains("Transfer-Encoding: chunked\r\n"));
    assert!(!prefix.contains("Content-Length:"));
    assert!(prefix.contains("data-initial-read=\"pending\""));
    assert!(prefix.contains("data-requested-language=\"ko\""));
    assert!(prefix.contains("내용을 불러오는 중입니다."));
    assert!(prefix.contains(&format!(
        "<p class=\"initial-recovery\"><a class=\"button\" data-native-navigation=\"true\" href=\"/?view=overview&amp;project={project}&amp;locale=ko&amp;language=ko\">페이지 새로고침</a>"
    )));
    assert!(prefix.contains(
        "<span data-native-reload-note>정확한 읽기 위치를 유지하려면 브라우저의 새로고침을 사용하세요.</span>"
    ));
    assert!(!prefix.contains("<span data-initial-ready"));
    assert!(!prefix.contains("<style>@supports not selector(body:has(*))"));
    let (_, pending_body) = prefix.split_once("</head>").expect("initial body");
    assert!(!pending_body.contains("<article class=\"doc\""));
    let body = decode_chunks(&output.bytes);
    assert_eq!(body.matches("<script data-viewer-reading>").count(), 1);
    assert_eq!(body.matches("id=\"viewer-content\"").count(), 1);
    assert!(body.contains("<div data-initial-content><template data-initial-head>"));
    assert!(body.contains("<section id=\"overview\""));
    assert!(body.contains("<span data-initial-ready data-initial-status=\"200\" hidden>"));
    assert!(body.contains("<style>@supports not selector(body:has(*))"));
    assert!(body.ends_with("</body></html>"));
    assert_eq!(
        before,
        server
            .adapter()
            .operations()
            .canonical_basis(project)
            .expect("after")
    );
    let fetch = exchange(
        &server,
        format!("GET / HTTP/1.1\r\nHost: {AUTHORITY}\r\nSec-Fetch-Dest: empty\r\n\r\n"),
    );
    assert!(fetch.contains("Content-Length:"));
    assert!(!fetch.contains("Transfer-Encoding:"));
    assert!(!fetch.contains("data-initial-read=\"pending\""));
    assert!(!fetch.contains("class=\"initial-recovery\""));
}

#[test]
fn missing_document_work_and_forbidden_origin_fail_before_streaming() {
    let (_temporary, server, _project) = setup();
    let missing = exchange(
        &server,
        initial_document("/?view=work&work=00000000000000000000000000000000"),
    );
    assert!(missing.starts_with("HTTP/1.1 404"));
    assert!(missing.contains("data-unavailable-work=\"00000000000000000000000000000000\""));
    assert!(missing.contains("content=\"work-not-found\""));
    assert!(!missing.contains("<meta name=\"volicord-observation\""));
    assert!(!missing.contains("Transfer-Encoding:"));
    let forbidden = initial_document("/").replace(
        "Sec-Fetch-Site: none",
        "Origin: https://example.invalid\r\nSec-Fetch-Site: none",
    );
    let denied = exchange(&server, forbidden);
    assert!(denied.starts_with("HTTP/1.1 403"));
    assert!(!denied.contains("data-initial-read=\"pending\""));
}

#[test]
fn disconnected_initial_reader_does_not_write_a_second_response() {
    let (_temporary, server, project) = setup();
    let before = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("before");
    let mut output = StreamingCapture {
        fail_after_shell: true,
        ..Default::default()
    };
    assert!(server
        .serve_connection(&mut Cursor::new(initial_document("/")), &mut output)
        .is_err());
    assert_eq!(
        String::from_utf8_lossy(&output.bytes)
            .matches("HTTP/1.1 ")
            .count(),
        1
    );
    assert!(!String::from_utf8_lossy(&output.bytes).contains("<span data-initial-ready"));
    assert_eq!(
        before,
        server
            .adapter()
            .operations()
            .canonical_basis(project)
            .expect("after")
    );
}

#[test]
fn storage_failure_after_initial_frame_finishes_with_explicit_error() {
    struct InterruptAfterFrame {
        bytes: Vec<u8>,
        store: std::path::PathBuf,
        held: std::path::PathBuf,
        moved: bool,
    }
    impl std::io::Write for InterruptAfterFrame {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            if !self.moved {
                std::fs::rename(&self.store, &self.held)?;
                self.moved = true;
            }
            Ok(())
        }
    }
    let (_temporary, server, project) = setup();
    let ops = server.adapter().operations();
    let before = ops.canonical_basis(project).expect("before");
    let store = ops.layout().canonical_store();
    let held = store.with_extension("held");
    let mut output = InterruptAfterFrame {
        bytes: Vec::new(),
        store,
        held,
        moved: false,
    };
    let served = server.serve_connection(
        &mut Cursor::new(initial_document(
            "/?view=work&q=a%26b&sort=name&locale=ko&language=ko",
        )),
        &mut output,
    );
    if output.moved {
        std::fs::rename(&output.held, &output.store).expect("restore fixture");
    }
    served.expect("complete error response");
    let body = decode_chunks(&output.bytes);
    assert!(body.contains("data-initial-status=\"422\""));
    assert!(body.contains("class=\"page-navigation-error\" role=\"alert\""));
    let recovery = body
        .split_once("<div data-initial-content>")
        .expect("completed recovery frame")
        .1;
    assert!(recovery.contains("class=\"project-navigation\""));
    assert!(recovery.contains("id=\"viewer-content\""));
    assert!(recovery.contains("<summary>오류 상세</summary>"));
    assert!(recovery.contains("data-retry-page=\"true\" hidden"));
    let reload = recovery
        .split_once("data-native-navigation=\"true\"")
        .expect("native reload")
        .1;
    for field in [
        "view=work",
        "q=a%26b",
        "sort=name",
        "locale=ko",
        "language=ko",
    ] {
        assert!(reload.split('>').next().unwrap_or_default().contains(field));
    }
    assert!(!recovery.contains("class=\"nav-count\""));
    assert!(!body.contains("<section id=\"overview\""));
    assert_eq!(
        String::from_utf8_lossy(&output.bytes)
            .matches("HTTP/1.1 ")
            .count(),
        1
    );
    assert_eq!(before, ops.canonical_basis(project).expect("restored"));
}

#[test]
fn fast_work_identity_checks_use_exact_canonical_goals_without_writes() {
    let (_temporary, server, project) = setup();
    let ops = server.adapter().operations();
    let goal = ops
        .record_current_host_user_context(
            project,
            "test".into(),
            "identity".into(),
            "a bounded goal".into(),
            volicord_context::ContextItemRole::Goal,
            "a bounded goal".into(),
        )
        .expect("Goal");
    let preference = ops
        .record_current_host_user_context(
            project,
            "test".into(),
            "identity".into(),
            "a stated preference".into(),
            volicord_context::ContextItemRole::Preference,
            "a stated preference".into(),
        )
        .expect("Preference");
    let foreign = ops
        .initialize_project("Other", None)
        .expect("other Project")
        .project
        .id;
    let before = ops.canonical_basis(project).expect("before");
    assert!(ops
        .work_identity_available(project, goal.context_item_id)
        .expect("exact Goal"));
    assert!(!ops
        .work_identity_available(project, preference.context_item_id)
        .expect("non Goal"));
    assert!(!ops
        .work_identity_available(foreign, goal.context_item_id)
        .expect("foreign Goal"));
    assert!(!ops
        .work_identity_available(
            project,
            volicord_context::ContextItemId::from_bytes([0; 16])
        )
        .expect("missing"));
    assert_eq!(before, ops.canonical_basis(project).expect("after"));
    let absent = tempfile::tempdir().expect("temp");
    let unreadable = LocalOperations::new(
        RuntimeLayout::new(absent.path().join("uninitialized")).expect("layout"),
    );
    assert!(
        unreadable
            .work_identity_available(project, goal.context_item_id)
            .is_err(),
        "missing storage is not a successful absent-Goal read"
    );
    assert!(
        !absent.path().join("uninitialized").exists(),
        "read-only lookup does not initialize storage"
    );
}

fn post(path: &str, body: &str, request_authenticity: &str) -> String {
    let body = format!("{body}&request_authenticity={request_authenticity}");
    post_with_context(
        path,
        &body,
        Some(AUTHORITY),
        Some(&format!("http://{AUTHORITY}")),
        Some("same-origin"),
    )
}

fn post_with_context(
    path: &str,
    body: &str,
    host: Option<&str>,
    origin: Option<&str>,
    fetch_site: Option<&str>,
) -> String {
    let host = host.map_or(String::new(), |value| format!("Host: {value}\r\n"));
    let origin = origin.map_or(String::new(), |value| format!("Origin: {value}\r\n"));
    let fetch_site = fetch_site.map_or(String::new(), |value| {
        format!("Sec-Fetch-Site: {value}\r\n")
    });
    format!(
        "POST {path} HTTP/1.1\r\n{host}{origin}{fetch_site}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

fn request_authenticity(response: &str) -> String {
    let marker = "name=\"request_authenticity\" value=\"";
    let start = response.find(marker).expect("request authenticity field") + marker.len();
    let end = response[start..]
        .find('"')
        .map(|offset| start + offset)
        .expect("request authenticity value end");
    response[start..end].to_owned()
}

fn new_guarded_request(
    server: &ViewerServer,
    project: ProjectId,
) -> volicord_operations::GuardedEffectCandidate {
    let now = SystemClock.now().expect("clock");
    server
        .adapter()
        .operations()
        .create_guarded_request(GuardedEffectDraft {
            project_id: project,
            exact_action: "publish release".into(),
            target: "registry/example".into(),
            expected_effect: "public release".into(),
            risk: GuardedRisk {
                category: GuardedEffectCategory::ExternalDeploymentOrPublicPublication,
                concrete_consequence: "public artifact".into(),
            },
            scope: vec!["release:example".into()],
            expires_at: TimestampMicros::from_unix_micros(now.as_unix_micros() + 60_000_000),
            requesting_provenance: RequestingProvenance {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "test-agent".into(),
                },
                host: Some("codex".into()),
                session: Some("guarded-http".into()),
                basis: vec!["test".into()],
            },
        })
        .expect("create Guarded request")
}

#[test]
fn guarded_http_fallback_preserves_exact_request_revision_and_source() {
    let (_temporary, server, project) = setup();
    let request = new_guarded_request(&server, project);
    let shown = exchange(
        &server,
        format!(
            "GET /guarded/{} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n",
            request.confirmation_request_identity
        ),
    );
    assert!(shown.contains(&request.confirmation_request_identity.to_string()));
    assert!(shown.contains(&request.effect_fingerprint));
    assert!(shown.contains(&format!(
        "request_revision\" value=\"{}",
        request.request_revision
    )));
    assert!(!shown.contains("<nav"));
    assert!(!shown.contains("volicord-observation"));
    assert!(!shown.contains("No Work"));
    let request_authenticity = request_authenticity(&shown);
    let before_rejection = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("canonical basis before rejected Guarded response");
    let rejected = exchange(
        &server,
        post_with_context(
            "/guarded/confirm",
            &format!(
                "confirmation_request_id={}&request_revision={}&effect_fingerprint={}&confirmation_decision=confirm&user_turn=Rejected+cross-site+response&guarded={}&request_authenticity={}",
                request.confirmation_request_identity,
                request.request_revision,
                request.effect_fingerprint,
                request.confirmation_request_identity,
                request_authenticity,
            ),
            Some(AUTHORITY),
            Some(&format!("http://{AUTHORITY}")),
            Some("cross-site"),
        ),
    );
    assert!(rejected.starts_with("HTTP/1.1 403 Forbidden"), "{rejected}");
    assert_eq!(
        server
            .adapter()
            .operations()
            .canonical_basis(project)
            .expect("canonical basis after rejected Guarded response"),
        before_rejection
    );
    assert!(
        GuardedStore::open(server.adapter().operations().layout().guarded_store())
            .expect("open Guarded store after rejection")
            .response(
                request.confirmation_request_identity,
                request.request_revision,
            )
            .expect("read rejected Guarded response")
            .is_none()
    );

    let response = exchange(
        &server,
        post(
            "/guarded/confirm",
            &format!(
                "confirmation_request_id={}&request_revision={}&effect_fingerprint={}&confirmation_decision=confirm&user_turn=Confirm+this+exact+release&guarded={}",
                request.confirmation_request_identity,
                request.request_revision,
                request.effect_fingerprint,
                request.confirmation_request_identity,
            ),
            &request_authenticity,
        ),
    );
    assert!(response.starts_with("HTTP/1.1 303 See Other"), "{response}");
    let stored = GuardedStore::open(server.adapter().operations().layout().guarded_store())
        .expect("open Guarded store")
        .response(
            request.confirmation_request_identity,
            request.request_revision,
        )
        .expect("read exact response")
        .expect("stored response");
    assert_eq!(stored.decision, ConfirmationDecision::Confirmed);
    assert_eq!(stored.effect_fingerprint, request.effect_fingerprint);
    assert_eq!(stored.request_revision, request.request_revision);
    let canonical = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("canonical basis");
    assert!(canonical
        .sources
        .iter()
        .any(|basis| basis.source.id == stored.user_response_source_id));
}

#[test]
fn guarded_form_round_trips_work_catalogue_context() {
    let (_temporary, server, project) = setup();
    let basis = format!("sha256:{}", "a".repeat(64));
    for (query, expected) in [
        (
            "view=work".to_owned(),
            vec!["view=work", "page=0", "sort=recent"],
        ),
        (
            format!("view=work&q=needle&page=2&sort=name&state=paused&basis={basis}"),
            vec![
                "view=work",
                "q=needle",
                "page=2",
                "sort=name",
                "state=paused",
            ],
        ),
    ] {
        let candidate = new_guarded_request(&server, project);
        let shown = exchange(
            &server,
            format!(
                "GET /guarded/{}?{query} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n",
                candidate.confirmation_request_identity,
            ),
        );
        assert!(shown.starts_with("HTTP/1.1 200 OK"));
        let form = shown
            .split_once("<form class=\"action-form\"")
            .expect("rendered Guarded form")
            .1
            .split_once("</form>")
            .expect("end of Guarded form")
            .0;
        let encode = |value: &str| value.replace(':', "%3A");
        let mut fields = form
            .split("<input type=\"hidden\" name=\"")
            .skip(1)
            .map(|field| {
                let (name, value) = field.split_once("\" value=\"").expect("hidden field");
                let (value, _) = value.split_once('"').expect("end of hidden value");
                format!("{name}={}", encode(value))
            })
            .collect::<Vec<_>>();
        fields.push("confirmation_decision=deny".into());
        fields.push("user_turn=Local+synthetic+response".into());
        let post_form = |fields: &[String]| {
            exchange(
                &server,
                post_with_context(
                    "/guarded/confirm",
                    &fields.join("&"),
                    Some(AUTHORITY),
                    Some(&format!("http://{AUTHORITY}")),
                    Some("same-origin"),
                ),
            )
        };
        let mut with_project = fields.clone();
        with_project.push(format!("project={project}"));
        let rejected = post_form(&with_project);
        assert!(rejected.starts_with("HTTP/1.1 400 Bad Request"));
        assert!(rejected.ends_with("unknown field: project\n"));
        let response = post_form(&fields);
        assert!(response.starts_with("HTTP/1.1 303 See Other"), "{response}");
        let location = response
            .lines()
            .find_map(|line| line.strip_prefix("Location: "))
            .expect("Guarded return URL");
        let retained = location.split_once('?').expect("return context").1;
        for field in expected.into_iter().chain(["locale=en", "language=en"]) {
            assert!(
                retained.split('&').any(|value| value == field),
                "{location}"
            );
        }
        if query.contains("basis=") {
            assert!(retained.contains(&format!("basis={}", encode(&basis))));
        }
        let stored = GuardedStore::open(server.adapter().operations().layout().guarded_store())
            .expect("open Guarded store")
            .response(
                candidate.confirmation_request_identity,
                candidate.request_revision,
            )
            .expect("read exact response")
            .expect("stored response");
        assert_eq!(stored.decision, ConfirmationDecision::Denied);
    }
}

#[test]
fn concurrent_guarded_http_responses_commit_one_source_and_preserve_unrelated_context() {
    let (_temporary, server, project) = setup();
    let operations = server.adapter().operations();
    let unrelated = operations
        .initialize_project("Unrelated confirmation control", None)
        .expect("unrelated Project")
        .project
        .id;
    let unrelated_before = operations
        .canonical_basis(unrelated)
        .expect("unrelated before");
    let request = new_guarded_request(&server, project);
    let before = operations.canonical_basis(project).expect("before");
    let runtime = operations.layout().root().to_path_buf();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles = (0..2).map(|_| {
        let runtime = runtime.clone();
        let request = request.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            let server = ViewerServer::new(
                ViewerAdapter::new(LocalOperations::new(RuntimeLayout::new(runtime).expect("layout"))),
                project, ViewerLocale::English, ViewerView::Overview, "en".into(),
                AUTHORITY.parse().expect("authority"),
            ).expect("server");
            let shown = exchange(&server, format!(
                "GET /guarded/{} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n", request.confirmation_request_identity));
            let token = request_authenticity(&shown);
            let body = format!(
                "confirmation_request_id={}&request_revision={}&effect_fingerprint={}&confirmation_decision=confirm&user_turn=Confirm+the+exact+test+request&guarded={}",
                request.confirmation_request_identity, request.request_revision,
                request.effect_fingerprint, request.confirmation_request_identity,
            );
            barrier.wait();
            exchange(&server, post("/guarded/confirm", &body, &token))
        })
    }).collect::<Vec<_>>();
    let responses = handles
        .into_iter()
        .map(|h| h.join().expect("HTTP writer"))
        .collect::<Vec<_>>();
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.starts_with("HTTP/1.1 303"))
            .count(),
        1
    );
    assert_eq!(
        responses
            .iter()
            .filter(|r| r
                .contains("a confirmation response already exists for this exact request revision"))
            .count(),
        1
    );
    let after = operations.canonical_basis(project).expect("after");
    assert_eq!(after.sources.len(), before.sources.len() + 1);
    let response = GuardedStore::open(operations.layout().guarded_store())
        .expect("store")
        .response(
            request.confirmation_request_identity,
            request.request_revision,
        )
        .expect("response")
        .expect("one committed response");
    assert!(after
        .sources
        .iter()
        .any(|s| s.source.id == response.user_response_source_id));
    assert_eq!(
        unrelated_before,
        operations
            .canonical_basis(unrelated)
            .expect("unrelated after")
    );
}

#[test]
fn malformed_unknown_and_oversized_requests_fail_without_mutation() {
    let (_temporary, server, project) = setup();
    let before = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("basis before malformed requests");
    let malformed = exchange(
        &server,
        format!("GET /?view=impossible HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
    );
    assert!(malformed.starts_with("HTTP/1.1 400 Bad Request"));
    let unknown = exchange(
        &server,
        format!("GET /not-a-view HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
    );
    assert!(unknown.starts_with("HTTP/1.1 404 Not Found"));
    let method = exchange(
        &server,
        format!("PUT / HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
    );
    assert!(method.starts_with("HTTP/1.1 405 Method Not Allowed"));
    let oversized = exchange(
        &server,
        format!("POST /memory/forget HTTP/1.1\r\nHost: {AUTHORITY}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 65537\r\n\r\n"),
    );
    assert!(oversized.starts_with("HTTP/1.1 413 Payload Too Large"));
    let after = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("basis after malformed requests");
    assert_eq!(before, after);
}

#[test]
fn retired_routes_never_read_or_mutate_even_with_old_forms() {
    let (_temp, server, project) = setup();
    let before = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("before");
    for path in [
        "/inspection",
        "/inspection.json",
        "/?view=tools",
        "/?view=decisions",
        "/?view=code&scope=repository",
    ] {
        let response = exchange(
            &server,
            format!("GET {path} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
        );
        assert!(response.starts_with("HTTP/1.1 404"), "{response}");
        assert!(!response.contains("<nav"));
        assert!(!response.contains("request_authenticity"));
    }
    for path in [
        "/memory/context/correct",
        "/memory/decision/correct",
        "/memory/decision/supersede",
        "/memory/forget",
        "/documents/export",
    ] {
        for token in ["", "old-authenticity"] {
            let response = exchange(
                &server,
                post(path, "view=tools&tool=memory&user_turn=old+form", token),
            );
            assert!(response.starts_with("HTTP/1.1 404"), "{response}");
        }
    }
    assert_eq!(
        before,
        server
            .adapter()
            .operations()
            .canonical_basis(project)
            .expect("after")
    );
}

#[test]
fn work_reader_escapes_stored_text_and_keeps_host_origin_and_project_boundaries() {
    let (_temp, server, project) = setup();
    let work = server
        .adapter()
        .operations()
        .transition_work(
            project,
            volicord_operations::WorkTransition::StartNew {
                host: "test".into(),
                session: "escape".into(),
                user_turn: "Explain <script>stolen()</script>".into(),
                statement: "Explain <script>stolen()</script>".into(),
            },
        )
        .expect("Goal")
        .context_item_id;
    let before = server
        .adapter()
        .operations()
        .canonical_basis(project)
        .expect("before");
    let page = exchange(
        &server,
        format!("GET /?view=work&work={work} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
    );
    assert!(page.starts_with("HTTP/1.1 200"));
    assert!(page.contains("&lt;script&gt;stolen()&lt;/script&gt;"));
    assert!(!page.contains("<script>stolen()"));
    for (headers, expected) in [
        ("Host: foreign.invalid\r\n".to_owned(), 421),
        (
            format!("Host: {AUTHORITY}\r\nOrigin: https://foreign.invalid\r\n"),
            403,
        ),
        (
            format!("Host: {AUTHORITY}\r\nSec-Fetch-Site: cross-site\r\n"),
            403,
        ),
    ] {
        let response = exchange(
            &server,
            format!("GET /?view=work&work={work} HTTP/1.1\r\n{headers}\r\n"),
        );
        assert!(response.starts_with(&format!("HTTP/1.1 {expected}")));
        assert!(!response.contains("stolen"));
    }
    let foreign = server
        .adapter()
        .operations()
        .initialize_project("Foreign", None)
        .expect("Project")
        .project
        .id;
    let foreign_work = server
        .adapter()
        .operations()
        .transition_work(
            foreign,
            volicord_operations::WorkTransition::StartNew {
                host: "test".into(),
                session: "foreign".into(),
                user_turn: "private".into(),
                statement: "private".into(),
            },
        )
        .expect("foreign Goal")
        .context_item_id;
    let page = exchange(
        &server,
        format!("GET /?view=work&work={foreign_work} HTTP/1.1\r\nHost: {AUTHORITY}\r\n\r\n"),
    );
    assert!(page.starts_with("HTTP/1.1 404"));
    assert!(!page.contains("private"));
    assert_eq!(
        before,
        server
            .adapter()
            .operations()
            .canonical_basis(project)
            .expect("after")
    );
}
