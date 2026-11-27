//! Opening notices shared by document and Decision reading.
use super::{document_anchor, verification, ReaderAnswers, UnderstandingWork, ViewerRequest};
use super::{escape, text};
use volicord_context::{DecisionWorkScope, UserAcceptanceState};

pub(super) fn reading_warning(
    html: &mut String,
    _r: &ViewerRequest,
    kind: &str,
    severity: &str,
    title: &str,
    message: &str,
) {
    reading_notice(html, kind, severity, title, message, "");
}

/// State, impact and exact inspection actions share one notice boundary.
pub(super) fn reading_notice(
    html: &mut String,
    kind: &str,
    severity: &str,
    title: &str,
    message: &str,
    actions: &str,
) {
    let class = match kind {
        "failure" | "partial" => "reading-warning verification-opening-warning",
        _ => "reading-warning",
    };
    html.push_str(&format!("<aside class=\"{class}\" role=\"note\" aria-label=\"{}\" data-warning=\"{}\" data-severity=\"{}\"><strong>{}</strong><p>{}</p>{actions}</aside>", escape(title),escape(kind),escape(severity),escape(title),escape(message)));
}

fn notice_record_action(
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
    section: &str,
) -> String {
    let target = document_anchor(answers, if work.is_some() { section } else { "audit" });
    format!(
        "<div class=\"notice-actions\"><a class=\"inspection-action\" href=\"#{target}\">{}</a></div>",
        text(r.locale, "Inspect original records", "원래 기록 확인")
    )
}

pub(super) fn opening_context(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
    decision: Option<&volicord_projections::UnderstandingDecision>,
) {
    if let Some(basis) = answers
        .provenance
        .as_ref()
        .filter(|p| {
            matches!(
                p.subject,
                volicord_projections::ExplanationSubject::Repository(_)
            )
        })
        .and_then(|p| p.evidence.iter().find(|e| e.key == "repository_basis"))
    {
        let scope = if basis.content["repository"]["included_areas"]["file_count"].as_u64()
            == Some(0)
        {
            text(r.locale, "No included inventory files are retained; repository-wide coverage is not established.", "포함된 목록 파일이 보존되지 않았습니다. 저장소 전체 범위를 확인할 수 없습니다.")
        } else {
            text(r.locale, "Scope: the cited Sources. Inventory inclusion does not establish explanation coverage.", "설명 범위: 인용된 Source입니다. 목록에 포함되어도 설명한 것은 아닙니다.")
        };
        html.push_str(&format!(
            "<p class=\"scope-summary\" data-question=\"RepositoryScopeSummary\">{}</p>",
            scope
        ));
        if basis.content["capabilities"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| {
                c["state"].as_str() == Some("failed")
                    || c["freshness"]["state"].as_str() != Some("current")
            })
        {
            let actions = notice_record_action(r, answers, work, "audit");
            reading_notice(html, "analysis", "caution",
                text(r.locale, "Analysis limitation", "분석 한계"),
                text(r.locale, "Analysis includes failed or non-current capability reports. Read the explanation within those limits; inspect records for the exact reports.", "분석에 실패하거나 최신성을 확인할 수 없는 보고가 있습니다. 이 한계 안에서 설명을 읽고 정확한 보고는 기록에서 확인하세요."), &actions);
        }
    }
    use volicord_projections::ReadingCautionKind as Kind;
    verification::render_opening_failure(html, r, answers, work);
    if answers
        .cautions
        .iter()
        .any(|c| c.kind == Kind::PartialCheck && !c.historical)
    {
        let actions = notice_record_action(r, answers, work, "full-verification");
        reading_notice(
            html,
            "partial",
            "caution",
            text(r.locale, "Partial verification", "부분 검증"),
            text(
                r.locale,
                "The latest report covers part of the intended verification.",
                "최근 보고는 의도한 검증의 일부만 다룹니다.",
            ),
            &actions,
        );
    } else if work.is_none()
        && !answers.cautions.iter().any(|c| c.kind == Kind::FailedCheck)
        && answers.cautions.iter().any(|c| {
            matches!(
                c.kind,
                Kind::NotRun | Kind::CoverageUnknown | Kind::HistoricalCoverage
            )
        })
    {
        let actions = notice_record_action(r, answers, work, "audit");
        reading_notice(html,"unverified","note",text(r.locale,"Coverage remains unestablished", "검증 범위 미확인"),
            text(r.locale,"A reported pass or process exit does not establish current assertion coverage. Skips, historical results and unresolved comparison remain separate in the report.","보고된 통과나 프로세스 종료만으로 현재 assertion coverage를 확정하지 않습니다. 미실행·과거 결과·비교 미해결은 보고에서 구분됩니다."), &actions);
    }
    let rejected = work
        .and_then(|w| w.reading.answers.acceptance.as_ref())
        .is_some_and(|s| s.user_acceptance.state == UserAcceptanceState::Rejected);
    for fact in answers.facts.iter().filter(|a| {
        matches!(
            a.question.as_str(),
            "VerificationCoverage" | "SourceEvidenceGap" | "Conflicts" | "ReviewBasis"
        ) || (rejected && a.question == "UserAcceptance")
    }) {
        // A current independent article has its own range availability. Historical
        // record gaps belong with verification originals, not its opening narrative.
        if fact.question == "SourceEvidenceGap" && work.is_some() && answers.provenance.is_some() {
            continue;
        }
        // Detailed verification already carries these facts; avoid duplicate notices.
        if fact.question == "VerificationCoverage" {
            continue;
        }
        let (kind, severity, title) = match fact.question.as_str() {
            "SourceEvidenceGap" => (
                "source",
                "note",
                text(
                    r.locale,
                    "Supporting record Source gap",
                    "원래 기록의 Source 한계",
                ),
            ),
            "UserAcceptance" => (
                "rejected",
                "danger",
                text(
                    r.locale,
                    "Latest recorded acceptance: rejected",
                    "최근 기록된 수락: 거부",
                ),
            ),
            _ => (
                "review",
                "caution",
                text(
                    r.locale,
                    "Applicability needs review",
                    "적용 가능성 검토 필요",
                ),
            ),
        };
        let actions = notice_record_action(
            r,
            answers,
            work,
            if kind == "source" || kind == "history" {
                "verification-originals"
            } else {
                "audit"
            },
        );
        reading_notice(html, kind, severity, title, &fact.text, &actions);
    }
    if decision.is_some_and(|d| !matches!(d.decision.work_scope, DecisionWorkScope::WorkItem(_))) {
        for fact in answers
            .facts
            .iter()
            .filter(|a| a.question == "DeclaredScope")
        {
            html.push_str(&format!(
                "<p class=\"scope-summary\">{}</p>",
                escape(&fact.text)
            ));
        }
    }
}
