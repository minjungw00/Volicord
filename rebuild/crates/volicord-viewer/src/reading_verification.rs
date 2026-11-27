//! Presentation of admitted independent facts. Never parse a quotation into a
//! check identity, assertion, environment or a causal retest relationship.
use super::notices::reading_notice;
use super::*;
use volicord_projections::*;

pub(super) const INDIVIDUAL_REPORT_LIMIT: usize = 64;
const INDIVIDUAL_EXECUTION_LIMIT: usize = 32;

fn detail(value: &EvidenceDetail<String>, locale: ViewerLocale) -> &str {
    match value {
        EvidenceDetail::Observed(value) => value,
        EvidenceDetail::NotObserved => text(locale, "Not observed", "관측되지 않음"),
        EvidenceDetail::Unavailable => text(locale, "Unavailable", "이용 불가"),
    }
}
fn body_label(state: CommandBodyState, locale: ViewerLocale) -> &'static str {
    match state {
        CommandBodyState::Available => text(
            locale,
            "Available retained observation",
            "보존된 관측 이용 가능",
        ),
        CommandBodyState::NotRetained => text(locale, "Body not retained", "본문 미보존"),
        CommandBodyState::Deleted => text(locale, "Body deleted", "본문 삭제됨"),
        CommandBodyState::Expired => text(locale, "Body expired", "본문 보존 기간 만료"),
        CommandBodyState::Changed => text(locale, "Body changed", "본문 변경됨"),
        CommandBodyState::Invalidated => text(locale, "Body invalidated", "본문 무효화됨"),
        CommandBodyState::Unavailable => text(locale, "Body unavailable", "본문 이용 불가"),
    }
}
fn source_state(state: SourceEvidenceState, locale: ViewerLocale) -> &'static str {
    match state {
        SourceEvidenceState::Available => text(locale, "Available", "이용 가능"),
        SourceEvidenceState::Current => text(locale, "Current", "현재 유효"),
        SourceEvidenceState::Stale => text(locale, "Stale", "오래됨"),
        SourceEvidenceState::Unavailable => text(locale, "Unavailable", "이용 불가"),
        SourceEvidenceState::Unknown => text(locale, "Unknown", "알 수 없음"),
    }
}
fn termination(state: ExecutionTermination, locale: ViewerLocale) -> &'static str {
    match state {
        ExecutionTermination::Exited => text(locale, "Exited", "종료됨"),
        ExecutionTermination::SpawnFailed => text(locale, "Could not start", "시작 실패"),
        ExecutionTermination::Signaled => text(locale, "Terminated by signal", "시그널로 종료됨"),
        ExecutionTermination::Indeterminate => {
            text(locale, "Termination unknown", "종료 상태 알 수 없음")
        }
    }
}
fn instant(value: i64, locale: ViewerLocale) -> String {
    timestamp_label(TimestampMicros::from_unix_micros(value), locale)
}
fn stream(html: &mut String, label: &str, stream: &StreamCapture, locale: ViewerLocale) {
    let representation = match stream.representation {
        StreamRepresentation::WholeStream => {
            text(locale, "Whole captured stream", "캡처된 전체 스트림")
        }
        StreamRepresentation::BoundedExcerpt => text(locale, "Bounded excerpt", "제한된 발췌"),
        StreamRepresentation::Unavailable => text(locale, "Unavailable", "이용 불가"),
    };
    let completeness = match stream.capture_completeness {
        CaptureCompleteness::Complete => text(locale, "Complete capture", "완전한 캡처"),
        CaptureCompleteness::Incomplete => text(locale, "Incomplete capture", "불완전한 캡처"),
        CaptureCompleteness::Unobserved => text(
            locale,
            "Capture completeness unobserved",
            "캡처 완전성 미관측",
        ),
    };
    definition(html, label, &format!("{representation} · {completeness}"));
    definition(
        html,
        text(locale, "Observed bytes", "관측된 바이트"),
        &stream.observed_bytes.to_string(),
    );
    definition(
        html,
        text(locale, "Omitted bytes", "생략된 바이트"),
        &stream
            .omitted_bytes
            .map(|n| n.to_string())
            .unwrap_or_else(|| text(locale, "Not observed", "관측되지 않음").into()),
    );
}
fn check_anchor(answers: &ReaderAnswers<'_>, check: &VerificationReading) -> String {
    let key = serde_json::json!([
        check.original.checkpoint_id,
        check.original.checkpoint_revision,
        check.original.verification_index
    ]);
    format!(
        "{}-{}",
        document_anchor(answers, "check"),
        volicord_projections::explanation_text_hash(&key.to_string()).trim_start_matches("sha256:")
    )
}

pub(super) fn check_target(
    answers: &ReaderAnswers<'_>,
    index: usize,
    check: &VerificationReading,
) -> String {
    if index < INDIVIDUAL_REPORT_LIMIT {
        check_anchor(answers, check)
    } else {
        document_anchor(answers, "full-verification")
    }
}

pub(super) fn historical_check(
    check: &VerificationReading,
    report: &WorkVerificationReport,
) -> bool {
    check.applicability == VerificationApplicability::HistoricalAfterRecordedChange || report.checks.iter().any(|later|
        matches!(&later.retest_comparison, RetestComparison::Comparable {previous,later_assertion:volicord_context::AssertionState::Passed,..} if previous == &check.original))
}

pub(super) fn unresolved_failures(
    report: &WorkVerificationReport,
) -> impl Iterator<Item = &VerificationReading> {
    indexed_unresolved_failures(report).map(|(_, check)| check)
}

pub(super) fn indexed_unresolved_failures(
    report: &WorkVerificationReport,
) -> impl Iterator<Item = (usize, &VerificationReading)> {
    report.checks.iter().enumerate().filter(|(_, check)| {
        check.reported_state == ReportedCheckState::Failed && !historical_check(check, report)
    })
}

pub(super) fn has_pass_alongside_unresolved_failure(report: &WorkVerificationReport) -> bool {
    let mut latest_pass = None;
    let mut checkpoints_with_pass = std::collections::BTreeSet::new();
    for check in &report.checks {
        if check.reported_state == ReportedCheckState::Passed {
            latest_pass = latest_pass.max(Some(check.reported_at_unix_micros));
            checkpoints_with_pass.insert(&check.original.checkpoint_id);
        }
    }
    report.checks.iter().any(|failed| {
        failed.reported_state == ReportedCheckState::Failed
            && (latest_pass.is_some_and(|time| time > failed.reported_at_unix_micros)
                || checkpoints_with_pass.contains(&failed.original.checkpoint_id))
            && !historical_check(failed, report)
    })
}
pub(super) fn render_digest(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    report: &WorkVerificationReport,
) {
    html.push_str("<p class=\"verification-digest source-note\">");
    html.push_str(&escape(&report.report_summary(r.locale.fixed())));
    html.push_str(&format!(
        " <a href=\"#{}\">{}</a></p>",
        document_anchor(answers, "verification-originals"),
        text(r.locale, "Verification details", "검증 상세")
    ));
}

pub(super) fn render_followup(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    (index, check, run): (
        usize,
        &VerificationReading,
        &volicord_context::ScopedCheckRun,
    ),
) {
    let target = check_target(answers, index, check);
    let purpose = run
        .declaration
        .purpose
        .chars()
        .take(140)
        .collect::<String>();
    html.push_str(&format!("<p class=\"source-note publication-followup\"><strong>{}</strong> · {} <q lang=\"\">{}</q> <a href=\"#{target}\">{}</a></p>",
        text(r.locale, "Check after publication", "게시 이후 검증"),
        check.reported_state.label(r.locale.fixed()), escape(&purpose),
        text(r.locale,"Scope and environment","범위와 환경")));
}

/// Surface explicitly linked passing retries without resolving their earlier failure.
pub(super) fn render_linked_passing_retests(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    report: &WorkVerificationReport,
) {
    for (index, check, previous, reason) in rejected_passing_retests(report) {
        let target = check_target(answers, index, check);
        html.push_str(&format!(
            "<p class=\"source-note linked-passing-retest\">{} <a href=\"#{target}\">{}</a>",
            escape(comparison_limit(reason, r.locale)),
            text(
                r.locale,
                "Read the linked passing retry",
                "연결된 통과 재시도 보기"
            ),
        ));
        if let Some((prior_index, prior)) = report
            .checks
            .iter()
            .enumerate()
            .find(|(_, prior)| &prior.original == previous)
        {
            let target = check_target(answers, prior_index, prior);
            html.push_str(&format!(
                " · <a href=\"#{target}\">{}</a>",
                text(r.locale, "Earlier report", "이전 보고")
            ));
        }
        html.push_str("</p>");
    }
}

fn rejected_passing_retests(
    report: &WorkVerificationReport,
) -> impl Iterator<
    Item = (
        usize,
        &VerificationReading,
        &VerificationReference,
        ComparisonLimit,
    ),
> {
    report
        .checks
        .iter()
        .enumerate()
        .filter_map(|(index, check)| {
            let RetestComparison::NotComparable { previous, reason } = &check.retest_comparison
            else {
                return None;
            };
            (check.reported_state == ReportedCheckState::Passed)
                .then_some((index, check, previous, *reason))
        })
}

/// Preserve the structured comparison verdict beside the authored verification
/// narrative, where a passing result or matching file samples can otherwise
/// be mistaken for a comparable retest.
pub(super) fn render_pass_comparison_limits(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    report: &WorkVerificationReport,
    has_failure_picker: bool,
) {
    if has_failure_picker || rejected_passing_retests(report).next().is_none() {
        return;
    }
    html.push_str(&format!(
        "<div class=\"verification-comparison-note\"><p>{}</p><details class=\"comparison-report-picker\"><summary>{}</summary>",
        text(r.locale,
            "Some passing reruns could not be compared with their earlier reports.",
            "일부 통과 재실행은 이전 보고와 비교할 수 없습니다."),
        text(r.locale, "Inspect failed reports", "실패 보고 확인"),
    ));
    render_linked_passing_retests(html, r, answers, report);
    html.push_str("</details></div>");
}
fn check(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    check: &VerificationReading,
) {
    html.push_str(&format!("<section class=\"verification-check\" id=\"{}\" tabindex=\"-1\" data-checkpoint=\"{}\" data-check-index=\"{}\"><h4>{}: {}</h4><dl>",
        check_anchor(answers,check),escape(&check.original.checkpoint_id),check.original.verification_index,
        text(r.locale,"Checkpoint report", "Checkpoint 보고"),check.reported_state.label(r.locale.fixed())));
    definition(
        html,
        text(r.locale, "Check purpose / name", "검증 목적 / 이름"),
        detail(&check.intended_check, r.locale),
    );
    definition(
        html,
        text(r.locale, "Reported at", "보고 시각"),
        &instant(check.reported_at_unix_micros, r.locale),
    );
    definition(
        html,
        text(r.locale, "Assertion result", "검사 조건 결과"),
        detail(&check.assertion_result, r.locale),
    );
    definition(
        html,
        text(r.locale, "Applicability", "적용성"),
        match check.applicability {
            VerificationApplicability::HistoricalAfterRecordedChange => text(
                r.locale,
                "Historical: later changes were recorded",
                "과거 결과: 이후 변경이 기록됨",
            ),
            VerificationApplicability::CapturedArtifactsAtExecution => text(
                r.locale,
                "Captured artifacts at execution; current coverage unestablished",
                "실행 당시 관측 대상; 현재 확인 범위 미확인",
            ),
            VerificationApplicability::Unknown => text(
                r.locale,
                "Current applicability unestablished",
                "현재 적용 가능성 미확인",
            ),
        },
    );
    html.push_str("</dl>");
    if let Some(quote) = &check.original_outcome {
        html.push_str(&format!(
            "<p class=\"source-note\">{}</p><blockquote lang=\"\">{}</blockquote>",
            text(
                r.locale,
                "Original verification report quotation",
                "원래 검증 보고 인용"
            ),
            escape(quote)
        ));
    }
    html.push_str("<dl>");
    definition(
        html,
        text(r.locale, "Declared bounded coverage", "선언된 확인 범위"),
        detail(&check.declared_coverage, r.locale),
    );
    definition(
        html,
        text(
            r.locale,
            "Operator environment description",
            "작업자 환경 설명",
        ),
        detail(&check.declared_environment, r.locale),
    );
    definition(
        html,
        text(r.locale, "Comparable retest", "비교 가능한 재검증"),
        &comparison_label(&check.retest_comparison, r.locale),
    );
    html.push_str("</dl>");
    if let EvidenceDetail::Observed(run) = &check.scoped_run {
        html.push_str("<details class=\"scoped-check-basis\"><summary>");
        html.push_str(text(
            r.locale,
            "Original captured check and target basis",
            "원래 캡처한 검증 및 대상 근거",
        ));
        html.push_str("</summary><dl>");
        definition(html, "Check key", &run.declaration.key);
        definition(
            html,
            text(r.locale, "Declared assertion", "선언된 assertion"),
            &run.declaration.assertion,
        );
        definition(html, "Operation", &run.operation_id);
        definition(html, "Invocation fingerprint", &run.invocation_fingerprint);
        definition(html, "Analysis Snapshot", &run.analysis_snapshot_id);
        definition(html, "Repository Snapshot", &run.repository_snapshot_id);
        definition(
            html,
            "Repository Source",
            &run.repository_source_id.to_string(),
        );
        definition(html, "Work revision", &run.work_revision.to_string());
        definition(
            html,
            text(r.locale, "Started", "시작 시각"),
            &instant(run.started_at_unix_micros, r.locale),
        );
        definition(
            html,
            text(r.locale, "Ended", "종료 시각"),
            &instant(run.ended_at_unix_micros, r.locale),
        );
        definition(
            html,
            text(r.locale, "Artifact samples", "대상 표본"),
            if run.target_unchanged_during_run {
                text(
                    r.locale,
                    "Before/after hashes agree within declared paths",
                    "선언된 경로의 전후 해시 일치",
                )
            } else {
                text(
                    r.locale,
                    "Target changed or became unavailable during execution",
                    "실행 중 대상 변경 또는 이용 불가",
                )
            },
        );
        for artifact in &run.artifacts {
            definition(html, &artifact.path, &artifact.sha256);
        }
        if let Some(evidence) = &run.assertion_evidence {
            definition(
                html,
                text(
                    r.locale,
                    "Assertion evidence coordinates",
                    "Assertion 근거 좌표",
                ),
                &format!(
                    "{:?} bytes {}..{} · sha256:{}",
                    evidence.stream, evidence.start_byte, evidence.end_byte, evidence.sha256
                ),
            );
        }
        if let Some(link) = &run.retest {
            definition(
                html,
                text(
                    r.locale,
                    "Explicit comparison rationale",
                    "명시적 비교 근거",
                ),
                &link.rationale,
            );
            definition(
                html,
                text(r.locale, "Prior Command Source", "이전 명령 Source"),
                &link.source_id.to_string(),
            );
        }
        html.push_str("</dl><p class=\"source-note\">");
        html.push_str(text(r.locale,"Explicit local capture. Assertion and coverage are operator reports bound to retained stream coordinates. Artifact end-point samples prove neither an atomic snapshot nor whole-tree coverage. No trusted-host or human acceptance is established.", "명시적 로컬 캡처. Assertion과 coverage는 보존 스트림 좌표에 결속된 작업자 보고입니다. 대상 전후 표본은 원자적 snapshot이나 전체 트리 coverage를 확정하지 않습니다. 신뢰 호스트 캡처나 사용자 수락은 미확인입니다."));
        html.push_str("</p></details>");
    }
    html.push_str(&format!("<details><summary>{}</summary><p><a href=\"#{}\">Checkpoint {}@{} · verification[{}]</a></p><p>{}: {}</p><p>{}: {}</p></details></section>",
        text(r.locale,"Inspect original report identity", "원래 보고 식별자 검사"),document_anchor(answers,"audit"),
        escape(&check.original.checkpoint_id),check.original.checkpoint_revision,check.original.verification_index,
        text(r.locale,"Command Source", "명령 Source"),escape(check.source_id.as_deref().unwrap_or(text(r.locale,"None recorded", "기록 없음"))),
        text(r.locale,"Later changed Checkpoints", "이후 변경 Checkpoint"),escape(&check.later_changed_checkpoint_ids.join(", "))));
}

pub(super) fn render_verification(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    report: &WorkVerificationReport,
) {
    let checks = &report.checks[..report.checks.len().min(INDIVIDUAL_REPORT_LIMIT)];
    let executions = &report.executions[..report.executions.len().min(INDIVIDUAL_EXECUTION_LIMIT)];
    let standalone_checks = || {
        checks.iter().filter(|check| {
            !executions
                .iter()
                .any(|execution| check.source_id.as_deref() == Some(&execution.source_id))
        })
    };
    let displayed_entries = executions.len() + standalone_checks().count();
    html.push_str(&format!("<details class=\"reading-section verification-report\" id=\"{}\" tabindex=\"-1\"><summary>{} · {}{}</summary><p>{}</p><p class=\"source-note\">{}</p>",
        document_anchor(answers,"verification-records"),text(r.locale,"Individual verification records", "개별 검증 기록"),displayed_entries,text(r.locale," entries","개 항목"),
        text(r.locale,"Each entry is a Checkpoint verification report, not a test. Reported test counts remain attributed original text; repeated reports are not extra tests or newly observed runs. Observed executions have separate provenance. Exit status proves no assertions.", "각 항목은 테스트 개수가 아닌 Checkpoint 검증 보고입니다. 보고된 테스트 수는 원문에 귀속하며 반복 보고를 추가 테스트나 새 관측 실행으로 세지 않습니다. 실행 관측의 출처는 별도이며 종료 코드만으로 검사 조건의 충족 여부를 확정하지 않습니다."),
        if report.checks.iter().all(|c|matches!(c.scoped_run,EvidenceDetail::NotObserved)) {text(r.locale,"Comparison unresolved: no explicit comparable check/run relationship is retained. Environment, assertion detail and coverage are shown only when observed.","비교 미해결: 비교 가능한 검증·실행 관계가 명시적으로 보존되지 않았습니다. 환경·검사 조건 상세·확인 범위는 관측되었을 때만 표시합니다.")} else {text(r.locale,"Only explicit recorded relationships support comparison. Earlier failures remain original facts; environment and coverage descriptions are attributed operator reports.","명시적으로 기록된 관계만 비교를 뒷받침합니다. 이전 실패는 원래 사실로 보존하며 환경과 확인 범위 설명은 작업자 보고로 표시합니다.")}));
    if report.checks.is_empty() {
        html.push_str(&format!(
            "<p>{}</p>",
            text(
                r.locale,
                "No verification recorded in a Checkpoint",
                "Checkpoint에 기록된 검증 없음"
            )
        ));
    }
    // Identity joins only. Equal labels, statuses and adjacent times never merge runs.
    for execution in executions {
        html.push_str(&format!("<details class=\"verification-execution\" data-execution-source=\"{}\"><summary>{}</summary><header><p class=\"source-note\">{}</p></header><dl>",escape(&execution.source_id),escape(&execution.command_label),text(r.locale,"Recorded command label · one exact Source execution", "기록된 명령 라벨 · 하나의 정확한 Source 실행")));
        definition(
            html,
            text(r.locale, "Process termination", "프로세스 종료"),
            termination(execution.termination, r.locale),
        );
        definition(
            html,
            text(r.locale, "Numeric exit code", "숫자 종료 코드"),
            &execution
                .exit_code
                .map(|n| n.to_string())
                .unwrap_or_else(|| text(r.locale, "Not observed", "관측되지 않음").into()),
        );
        definition(
            html,
            text(r.locale, "Recorded at", "기록 시각"),
            &instant(execution.recorded_at_unix_micros, r.locale),
        );
        definition(
            html,
            text(r.locale, "Observation body", "관측 본문"),
            body_label(execution.body_state, r.locale),
        );
        definition(
            html,
            text(r.locale, "Source availability", "Source 가용성"),
            source_state(execution.source_status.availability, r.locale),
        );
        definition(
            html,
            text(r.locale, "Source freshness", "Source 최신성"),
            source_state(execution.source_status.freshness, r.locale),
        );
        definition(
            html,
            text(
                r.locale,
                "Execution environment observation",
                "실행 환경 관측",
            ),
            detail(&execution.environment, r.locale),
        );
        definition(
            html,
            text(r.locale, "Execution assertion interpretation", "실행의 검사 조건 해석"),
            match &execution.assertion_result {
                EvidenceDetail::NotObserved => text(r.locale,
                    "No assertion interpretation in this execution record; Checkpoint reports are separate.",
                    "이 실행 기록에는 검사 조건 해석이 없습니다. Checkpoint 보고는 별도입니다."),
                value => detail(value, r.locale),
            },
        );
        html.push_str("</dl>");
        match &execution.observation {
            EvidenceDetail::Observed(o) => {
                html.push_str("<dl>");
                definition(html,text(r.locale,"Started", "시작 시각"),&instant(o.started_at_unix_micros,r.locale));
                definition(html,text(r.locale,"Ended", "종료 시각"),&instant(o.ended_at_unix_micros,r.locale));
                definition(html,text(r.locale,"Target limitation", "대상 한계"),match o.target_state {
                    ExecutionTargetState::SelectedAnalysisOnlyNotRechecked => text(r.locale,"Selected analysis only; execution-time tree was not rechecked", "선택된 분석이며 실행 시점의 트리는 재확인하지 않았습니다"),
                    ExecutionTargetState::DeclaredArtifactsSampled => text(r.locale,"Declared artifact hashes sampled before and after execution; whole-tree coverage unestablished", "실행 전후 선언 대상 해시 표본; 전체 트리 확인 범위 미확인"),
                    ExecutionTargetState::DeclaredArtifactsChanged => text(r.locale,"Declared targets changed or became unavailable during execution", "실행 중 선언 대상 변경 또는 이용 불가"),
                });
                definition(html,text(r.locale,"Timeout detected", "시간 초과 감지"),if o.timeout_detected {text(r.locale,"Yes", "예")} else {text(r.locale,"No", "아니요")});
                definition(html,text(r.locale,"Cancellation requested", "취소 요청됨"),if o.cancellation_requested {text(r.locale,"Yes", "예")} else {text(r.locale,"No", "아니요")});
                definition(html,text(r.locale,"Signal number", "시그널 번호"),&o.signal_number.map(|n|n.to_string()).unwrap_or_else(||text(r.locale,"None observed", "관측 없음").into()));
                html.push_str("</dl><details><summary>");
                html.push_str(text(r.locale,"Target, capture and retention details", "대상·캡처·보존 상세"));
                html.push_str("</summary><dl>");
                definition(html,"Operation",&o.operation_id);
                definition(html,"Work revision",&o.work_revision.to_string());
                definition(html,"Analysis Snapshot",&o.analysis_snapshot_id);
                definition(html,"Repository Snapshot",&o.repository_snapshot_id);
                definition(html,"Repository Source",&o.repository_source_id);
                definition(html,text(r.locale,"Retained until", "보존 기한"),&instant(o.retained_until_unix_micros,r.locale));
                stream(html,"stdout",&o.stdout,r.locale);stream(html,"stderr",&o.stderr,r.locale);
                html.push_str("</dl></details>");
            },
            EvidenceDetail::NotObserved | EvidenceDetail::Unavailable => html.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,"Execution window, selected target and output capture are unavailable; only surviving canonical metadata is shown.","실행 시각·선택 대상·출력 캡처를 이용할 수 없습니다. 남아 있는 canonical 메타데이터만 표시합니다."))),
        }
        for c in checks
            .iter()
            .filter(|c| c.source_id.as_deref() == Some(&execution.source_id))
        {
            check(html, r, answers, c);
        }
        if !report
            .checks
            .iter()
            .any(|c| c.source_id.as_deref() == Some(&execution.source_id))
        {
            html.push_str(&format!(
                "<p class=\"source-note\">{}</p>",
                text(
                    r.locale,
                    "No Checkpoint assertion report is linked to this execution.",
                    "이 실행에 연결된 진행 기록의 검사 조건 보고가 없습니다."
                )
            ));
        }
        html.push_str(&format!(
            "<details><summary>{}</summary><dl>",
            text(r.locale, "Execution identity", "실행 식별자")
        ));
        definition(
            html,
            "Source",
            &format!("{}@{}", execution.source_id, execution.source_revision),
        );
        definition(
            html,
            "Invocation fingerprint",
            &execution.invocation_fingerprint,
        );
        html.push_str("</dl></details></details>");
    }
    for c in standalone_checks() {
        html.push_str(&format!(
            "<details class=\"verification-record-only\"><summary>{}</summary>",
            text(
                r.locale,
                "Recorded verification · execution details unavailable",
                "기록된 검증 · 실행 상세 이용 불가"
            )
        ));
        check(html, r, answers, c);
        html.push_str("</details>");
    }
    html.push_str(&format!(
        "<p class=\"source-note\">{}: {} / {} · {}: {} / {}. <a href=\"#{}\">{}</a></p></details>",
        text(
            r.locale,
            "Displayed verification reports / total reports",
            "표시된 검증 보고 / 전체 보고"
        ),
        checks.len(),
        report.checks.len(),
        text(
            r.locale,
            "Displayed executions / total",
            "표시된 실행 / 전체"
        ),
        executions.len(),
        report.executions.len(),
        document_anchor(answers, "audit"),
        text(r.locale, "Inspect complete originals", "전체 원본 검사")
    ));
}

fn comparison_label(comparison: &RetestComparison, locale: ViewerLocale) -> String {
    match comparison {
        RetestComparison::Unresolved => text(
            locale,
            "Not established. A different run's pass does not resolve this report.",
            "미확인. 다른 실행의 통과로 이 보고가 해결되지는 않습니다.",
        )
        .into(),
        RetestComparison::Comparable {
            previous,
            target_relation,
            earlier_assertion,
            later_assertion,
            ..
        } => format!(
            "{}: {}@{} verification[{}] · {:?} · {:?} → {:?}. {}",
            text(
                locale,
                "Explicit comparable rerun",
                "명시적 비교 가능 재실행"
            ),
            previous.checkpoint_id,
            previous.checkpoint_revision,
            previous.verification_index,
            target_relation,
            earlier_assertion,
            later_assertion,
            text(
                locale,
                "Original report remains recorded; comparison is limited to declared coverage.",
                "원래 보고는 보존하며 비교는 선언된 확인 범위로 제한됩니다."
            )
        ),
        RetestComparison::NotComparable { previous, reason } => format!(
            "{}: {}@{} verification[{}] · {}",
            text(
                locale,
                "Explicit link is not comparable",
                "명시적 연결은 비교 불가"
            ),
            previous.checkpoint_id,
            previous.checkpoint_revision,
            previous.verification_index,
            comparison_limit(*reason, locale)
        ),
    }
}

fn comparison_limit(reason: ComparisonLimit, locale: ViewerLocale) -> &'static str {
    match reason {
        ComparisonLimit::PriorRunUnavailable => text(
            locale,
            "Prior scoped run/revision unavailable",
            "이전 범위 실행 또는 revision 이용 불가",
        ),
        ComparisonLimit::CheckIdentityOrPurposeChanged => text(
            locale,
            "Check identity, purpose or intended assertion differs",
            "검증 식별자·목적 또는 의도한 검사 조건 다름",
        ),
        ComparisonLimit::InvocationChanged => {
            text(locale, "Invocation fingerprint differs", "호출 지문이 다름")
        }
        ComparisonLimit::CoverageMissingOrDifferent => text(
            locale,
            "Declared coverage missing or different",
            "선언된 확인 범위 누락 또는 다름",
        ),
        ComparisonLimit::EnvironmentMissingOrDifferent => text(
            locale,
            "Declared environment missing or different",
            "선언된 환경 누락 또는 다름",
        ),
        ComparisonLimit::TargetScopeChanged => text(
            locale,
            "Declared target path scope differs",
            "선언된 대상 경로 범위 다름",
        ),
        ComparisonLimit::TargetChangedDuringRun => text(
            locale,
            "Target changed or became unavailable during execution",
            "실행 중 대상 변경 또는 이용 불가",
        ),
        ComparisonLimit::TargetRelationContradicted => text(
            locale,
            "Measured artifact hashes contradict the declared target relation",
            "관측된 대상 해시와 선언된 대상 관계 불일치",
        ),
        ComparisonLimit::AssertionNotObserved => text(
            locale,
            "At least one assertion outcome was not observed",
            "하나 이상의 검사 조건 결과 미관측",
        ),
    }
}

pub(super) fn has_current_failure_notice(
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
) -> bool {
    answers.cautions.iter().any(|caution| {
        caution.kind == volicord_projections::ReadingCautionKind::FailedCheck
            && !work.is_some_and(|work| {
                let report = &work.reading.verification_report;
                report.checks.iter().any(|check| {
                    Some(&check.original) == caution.checkpoint.as_ref()
                        && historical_check(check, report)
                })
            })
    })
}

pub(super) fn render_opening_failure(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
) {
    if !has_current_failure_notice(answers, work) {
        return;
    }
    let mut actions = String::new();
    let pass_alongside_failure =
        work.is_some_and(|w| has_pass_alongside_unresolved_failure(&w.reading.verification_report));
    let completed = work.is_some_and(|w| w.state == UnderstandingWorkState::Completed);
    if let Some(w) = work {
        let unresolved =
            indexed_unresolved_failures(&w.reading.verification_report).collect::<Vec<_>>();
        let keys = unresolved
            .iter()
            .map(|(_, check)| failed_report_key(&check.original))
            .collect::<Vec<_>>()
            .join(" ");
        html.push_str(&format!(
            "<div data-failure-notice-work=\"{}\" data-failure-keys=\"{}\">",
            w.work_item_id,
            escape(&keys)
        ));
        actions.push_str(&format!("<div class=\"notice-actions failure-check-links\"><details class=\"notice-report-picker\"><summary class=\"inspection-action\">{}</summary><div class=\"notice-report-options\">",text(r.locale,"Inspect failed reports","실패 보고 확인")));
        let visible_count =
            unresolved.partition_point(|(index, _)| *index < INDIVIDUAL_REPORT_LIMIT);
        for (index, check) in &unresolved[..visible_count] {
            let target = check_target(answers, *index, check);
            let name = match &check.intended_check {
                volicord_projections::EvidenceDetail::Observed(name) if !name.trim().is_empty() => {
                    Some(name.as_str())
                }
                _ => None,
            };
            actions.push_str(&format!(
                "<div class=\"failure-report-option\"><a class=\"inspection-action\" href=\"#{target}\"><span>{}</span>",
                escape(name.unwrap_or(text(
                    r.locale,
                    "Check name not recorded",
                    "검증 이름 기록 없음"
                )))
            ));
            if name.is_none() {
                if let Some(original) = check
                    .original_outcome
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                {
                    // A labelled raw quotation, never an inferred test name
                    // or first-N semantic summary. The exact target below
                    // retains the complete original without this display cap.
                    let quote = original
                        .chars()
                        .take(volicord_projections::READING_TEXT_CHARACTER_LIMIT)
                        .collect::<String>();
                    let omitted = original.chars().count() - quote.chars().count();
                    actions.push_str(&format!(
                        "<small>{}</small><q lang=\"\">{}</q>",
                        text(r.locale, "Original report quotation", "보고 원문 인용"),
                        escape(&quote)
                    ));
                    if omitted > 0 {
                        actions.push_str(&format!(
                            "<small>{} {omitted} {}</small>",
                            text(r.locale, "Excerpt;", "발췌 ·"),
                            text(
                                r.locale,
                                "characters omitted; inspect this report for the complete original",
                                "자 생략 · 이 보고에서 전체 원문 확인"
                            )
                        ));
                    }
                }
            }
            actions.push_str(&format!(
                "<small>{}: {}</small></a>",
                text(r.locale, "Reported", "보고 시각"),
                escape(
                    &observation_time(TimestampMicros::from_unix_micros(
                        check.reported_at_unix_micros
                    ))
                    .map(|(instant, _)| instant)
                    .unwrap_or_else(|| text(
                        r.locale,
                        "Date unavailable",
                        "날짜 확인 불가"
                    )
                    .into())
                )
            ));
            if completed && pass_alongside_failure {
                actions.push_str(&format!("<button type=\"button\" class=\"failure-review-button\" data-failure-review=\"{}\" hidden>{}</button>",
                    escape(&failed_report_key(&check.original)),
                    text(r.locale,"Mark reviewed and hide warning","보고 확인 후 경고 숨기기")));
            }
            actions.push_str("</div>");
        }
        let outside = unresolved.len() - visible_count;
        if outside > 0 {
            actions.push_str(&format!(
                "<a class=\"inspection-action\" href=\"#{}\">{} · {outside}</a>",
                document_anchor(answers, "full-verification"),
                text(
                    r.locale,
                    "Other failed reports in full originals",
                    "전체 원문에서 나머지 실패 보고 확인"
                )
            ));
        }
        if unresolved.is_empty() {
            actions.push_str(&format!(
                "<a class=\"inspection-action\" href=\"#{}\">{}</a>",
                document_anchor(answers, "full-verification"),
                text(
                    r.locale,
                    "Inspect original verification records",
                    "검증 원문 확인"
                )
            ));
        }
        render_linked_passing_retests(&mut actions, r, answers, &w.reading.verification_report);
        actions.push_str("</div></details>");
        if completed && pass_alongside_failure {
            actions.push_str(
                "<p class=\"source-note\" role=\"status\" data-failure-review-status></p>",
            );
        }
        actions.push_str("</div>");
    }
    reading_notice(
        html,
        "failure",
        if pass_alongside_failure {
            "caution"
        } else {
            "danger"
        },
        if pass_alongside_failure {
            text(
                r.locale,
                "Retest comparison not established",
                "재검증 비교 미확인",
            )
        } else {
            text(
                r.locale,
                "Recorded verification failure",
                "기록된 검증 실패",
            )
        },
        if completed && pass_alongside_failure {
            text(
                r.locale,
                "Work complete. Some failures lack a comparable passing retest.",
                "작업 완료. 일부 실패에는 비교 가능한 재검증 통과 기록이 없습니다.",
            )
        } else if pass_alongside_failure {
            pass_with_unresolved_failure(r.locale)
        } else {
            text(
                r.locale,
                "No comparable passing retest is recorded.",
                "비교 가능한 재검증 통과 기록이 없습니다.",
            )
        },
        &actions,
    );
    if work.is_some() {
        html.push_str("</div>");
    }
}

fn pass_with_unresolved_failure(locale: ViewerLocale) -> &'static str {
    text(locale,
        "This Work also has passing reports. The record does not establish a comparable passing retest for every failed report listed here.",
        "이 작업에는 통과 보고도 있습니다. 확인 목록의 각 실패 보고에 대해 비교 가능한 재검증에서 통과했는지는 기록상 확인되지 않았습니다.")
}

pub(in crate::render) fn failed_report_badge<'a>(
    locale: ViewerLocale,
    work: volicord_context::ContextItemId,
    failures: impl Iterator<Item = &'a volicord_projections::VerificationReference>,
    target: Option<&str>,
) -> String {
    let keys = failures.map(failed_report_key).collect::<Vec<_>>();
    if keys.is_empty() {
        return String::new();
    }
    let count = keys.len();
    let keys = escape(&keys.join(" "));
    let label = text(locale, "Failed reports need review", "실패 보고 확인 필요");
    let (tag, link) = target.map_or(("span", String::new()), |href| {
        ("a", format!(" href=\"{}\"", escape(href)))
    });
    format!("<{tag} class=\"verification-status-badge\" data-unresolved-failed-reports=\"{count}\" data-failure-work=\"{work}\" data-failure-keys=\"{keys}\"{link} title=\"{}\"><svg viewBox=\"0 0 24 24\" width=\"15\" height=\"15\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M12 3 2 21h20zM12 9v5m0 3v1\"/></svg><span>{label} · <span data-visible-failure-count>{count}</span></span></{tag}>",text(locale,"Count of records that need review","확인이 필요한 보고 건수"))
}

fn failed_report_key(reference: &volicord_projections::VerificationReference) -> String {
    format!(
        "{}:{}:{}",
        reference.checkpoint_id, reference.checkpoint_revision, reference.verification_index
    )
}
