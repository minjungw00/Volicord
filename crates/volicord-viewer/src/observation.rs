//! Read-only render context; no observation or human verdict is inferred here.
use crate::{projected_readings, ViewerError, ViewerRequest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fmt::Write as _, fs, path::Path, sync::OnceLock};
use volicord_projections::{ExplanationReading, ExplanationSubject, ProjectProjection};

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
static PROCESS: OnceLock<Result<Value, String>> = OnceLock::new();
pub(crate) fn prime_process_binding() {
    let _ = PROCESS.get_or_init(process_binding);
}
#[cfg(target_os = "linux")]
fn process_binding() -> Result<Value, String> {
    let process = volicord_local_platform::LinuxProcessIdentity::current()
        .map_err(|error| format!("process identity unavailable: {error}"))?;
    Ok(
        json!({"pid":process.pid,"start_ticks":process.start_ticks,"boot_id":process.boot_id,
        "executable_path":process.executable_path,"executable_sha256":process.executable_sha256}),
    )
}
#[cfg(not(target_os = "linux"))]
fn process_binding() -> Result<Value, String> {
    Err("process observation is supported only on Linux".to_owned())
}
fn explanation(subject: ExplanationSubject, reading: Option<&ExplanationReading>) -> Value {
    let (kind, identity) = match subject {
        ExplanationSubject::Work(id) => ("work", id.to_string()),
        ExplanationSubject::WorkName(id) => ("work_name", id.to_string()),
        ExplanationSubject::WorkSummary(id) => ("work_summary", id.to_string()),
        ExplanationSubject::Decision(id) => ("decision", id.to_string()),
        ExplanationSubject::Repository(id) => ("repository", id.to_string()),
    };
    let content = reading.and_then(|r| r.content.as_ref());
    json!({"kind":kind,"identity":identity,
        "state":reading.map(|r| json!(r.state)).unwrap_or(json!("unavailable")),
        "plan_fingerprint":content.map(|c| &c.realization.plan_fingerprint),
        "generated_at_unix_micros":content.map(|c| c.generated_at_unix_micros),
        "realization_sha256":content.and_then(|c| serde_json::to_vec(&c.realization).ok()).map(|b| digest(&b))})
}
pub(crate) fn context(
    runtime: &Path,
    request: &ViewerRequest,
    projection: &ProjectProjection,
) -> Result<Value, ViewerError> {
    let process = PROCESS
        .get_or_init(process_binding)
        .as_ref()
        .map_err(|s| ViewerError::new(s.clone()))?;
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random).map_err(|_| ViewerError::new("render identity unavailable"))?;
    let mut render_id = String::with_capacity(random.len() * 2);
    for byte in random {
        write!(render_id, "{byte:02x}").expect("writing to a String");
    }
    let mut subjects = std::collections::BTreeMap::new();
    let scope = projected_readings::ReadingScope::LiveObservation(&request.view);
    for group in projected_readings::subject_readings(projection, scope) {
        if let Some(subject) = group.subject {
            let reading = group.in_language(&request.requested_language).next();
            subjects.insert(subject.key(), explanation(subject, reading));
        }
    }
    for (work, provenance) in projected_readings::catalogue_publications(projection) {
        subjects.insert(provenance.subject.key(), json!({
            "kind": if matches!(provenance.subject, ExplanationSubject::WorkName(_)) { "work_name" } else { "work_summary" },
            "identity":work.to_string(),"state":"current","plan_fingerprint":provenance.fingerprint,
            "generated_at_unix_micros":provenance.generated_at_unix_micros,
            "realization_sha256":provenance.realization_fingerprint.strip_prefix("sha256:").unwrap_or(&provenance.realization_fingerprint)
        }));
    }
    let sources=projection.source_catalog.iter().map(|s| json!({"identity":s.source.id.to_string(),
        "availability":format!("{:?}",s.availability).to_lowercase(),"freshness":format!("{:?}",s.freshness).to_lowercase(),
        "snapshot_basis":s.snapshot_basis})).collect::<Vec<_>>();
    let source_bytes = serde_json::to_vec(&sources)
        .map_err(|_| ViewerError::new("source observation encoding failed"))?;
    let runtime = fs::canonicalize(runtime)
        .map_err(|_| ViewerError::new("Runtime observation identity unavailable"))?;
    Ok(
        json!({"kind":"volicord_viewer_observation_context","schema_version":1,
        "render_id":render_id,"mode":"live","process":process,
        "runtime_binding":digest(runtime.as_os_str().as_encoded_bytes()),"project_id":request.project_id.to_string(),
        "locale":super::render::locale_key(request.locale),"language":request.requested_language,
        "view":request.view.fields().into_iter().collect::<std::collections::BTreeMap<_,_>>(),
        "selected_work":projection.selected_work.as_ref().map(|w|w.work_item_id.to_string()),
        "selected_decision":projection.selected_decision.as_ref().map(|d|d.decision.decision_id.to_string()),
        "canonical_read_fingerprint":projection.canonical_read_fingerprint,
        "source_state_sha256":digest(&source_bytes),"source_count":sources.len(),
        "analysis":projection.resume.snapshots.iter().map(|s|json!({"analysis_snapshot":s.analysis_snapshot.to_string(),
            "repository_snapshot":s.repository_snapshot.to_string(),"freshness":format!("{:?}",s.freshness.state).to_lowercase()})).collect::<Vec<_>>(),
        "explanations":subjects.into_values().collect::<Vec<_>>()}),
    )
}
