//! Purpose-oriented sections shared by live and whole-snapshot rendering.
use super::*;
use crate::ViewerView;
use volicord_projections::{ArticleLayer, ArticleSection};

pub(crate) fn url(request: &ViewerRequest, view: &ViewerView) -> String {
    let mut fields = view.fields();
    fields.push(("project", request.project_id.to_string()));
    fields.push(("locale", locale_key(request.locale).into()));
    fields.push(("language", request.requested_language.clone()));
    format!(
        "/?{}",
        fields
            .into_iter()
            .map(|(k, v)| format!("{k}={}", percent_encode(&v)))
            .collect::<Vec<_>>()
            .join("&")
    )
}
fn link(
    html: &mut String,
    request: &ViewerRequest,
    view: ViewerView,
    label: &str,
    fragment: Option<&str>,
) {
    let href = fragment
        .map(|id| format!("#{id}"))
        .unwrap_or_else(|| url(request, &view));
    html.push_str(&format!(
        "<a href=\"{}\">{}</a>",
        escape(&href),
        escape(label)
    ));
}
pub(super) fn contextual_limits(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    _snapshot: bool,
) {
    let issues = p
        .answer_issues
        .iter()
        .filter(|i| i.kind != ProjectionIssueKind::Bound)
        .collect::<Vec<_>>();
    if issues.is_empty() && p.answer_capability_gaps.is_empty() {
        return;
    }
    html.push_str("<aside class=\"contextual-limits\"><h3>");
    html.push_str(text(r.locale, "Limits of this answer", "이 설명의 한계"));
    html.push_str("</h3><ul class=\"gap-list\">");
    for issue in issues {
        list_item(html, &format!("{}: {}", issue.affected_scope, issue.reason));
    }
    for gap in &p.answer_capability_gaps {
        list_item(
            html,
            &format!(
                "{} · {} · {} · {}: {}. {} {}",
                gap.area,
                capability_label(gap.capability, r.locale),
                capability_state_label(gap.state, r.locale),
                freshness_state_label(gap.freshness.state, r.locale),
                gap.reason,
                gap.user_visible_consequence.as_deref().unwrap_or(text(
                    r.locale,
                    "This scope cannot support a complete current code answer.",
                    "이 범위로 완전한 현재 코드 설명을 뒷받침할 수 없습니다."
                )),
                gap.usable_remainder.as_deref().unwrap_or(text(
                    r.locale,
                    "Canonical memory remains readable.",
                    "정식 기억은 계속 읽을 수 있습니다."
                ))
            ),
        );
    }
    html.push_str("</ul><p class=\"next-action\">");
    html.push_str(text(
        r.locale,
        "Use volicord status and volicord doctor for detailed coverage and recovery.",
        "자세한 범위와 복구는 volicord status와 volicord doctor로 확인하세요.",
    ));
    html.push_str("</p></aside>");
}
fn overview(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
    snapshot: bool,
) {
    if let Some(catalogue) = &p.work_catalogue {
        super::catalogue::overview(html, r, p, u, catalogue);
        return;
    }
    html.push_str("<section id=\"overview\" class=\"snapshot-page\"><p class=\"eyebrow\">PROJECT OVERVIEW</p>");
    heading(html, 1, &p.overview.project_name);
    if snapshot {
        html.push_str(&format!("<p class=\"snapshot-link-help source-note\">{}</p>",text(r.locale,
        "Choose a page above. If a saved section link brought you here, that section is unavailable in this snapshot.",
        "위에서 읽을 문서를 선택하세요. 저장한 문단 링크로 이곳에 왔다면 이 스냅샷에서 해당 문단을 사용할 수 없습니다.")));
    }
    project_purpose(html, r, u);
    repository_introduction(html, r, p, snapshot);

    html.push_str(&format!("<div class=\"section-heading\"><div><h2>{}</h2></div><a class=\"button secondary\" href=\"{}\">{} →</a></div>",
        text(r.locale,"Recent Work","최근 작업"),
        if snapshot { "#works".into() } else { escape(&url(r,&ViewerView::Work {work:None})) },
        text(r.locale,"All Work","전체 작업 보기")));
    html.push_str(&format!("<p class=\"source-note\">{}</p><div class=\"work-list\">",text(r.locale,"Interpretations are based on Sources; verification, review and acceptance follow the original records.","Source에 근거한 해석 · 검증·검토·수락 상태는 원래 기록을 따릅니다.")));
    let mut recent = p
        .work_history
        .iter()
        .chain(&u.work_overview.current.items)
        .chain(&u.work_overview.completed.items)
        .chain(&u.work_overview.remaining.items)
        .collect::<Vec<_>>();
    recent.sort_by_key(|w| std::cmp::Reverse(w.observed_at));
    let mut seen = std::collections::BTreeSet::new();
    for w in recent
        .into_iter()
        .filter(|w| seen.insert(w.work_item_id))
        .take(3)
    {
        work_summary(html, r, w, snapshot);
    }
    if p.work_count == 0 {
        empty_state(
            html,
            text(
                r.locale,
                "No Work has been recorded.",
                "기록된 작업이 없습니다.",
            ),
        );
    }
    html.push_str("</div></section>");
}
pub(super) fn project_purpose(html: &mut String, r: &ViewerRequest, u: &ProjectUnderstanding) {
    if u.project_purpose.is_empty() {
        html.push_str(&format!(
            "<p class=\"purpose-absence\">{}</p>",
            text(
                r.locale,
                "No Project purpose has been recorded.",
                "기록된 프로젝트 목적이 없습니다."
            )
        ));
        return;
    }
    html.push_str("<section class=\"project-goal\">");
    heading(html, 2, text(r.locale, "Project purpose", "프로젝트 목적"));
    {
        for purpose in &u.project_purpose {
            html.push_str(&format!("<p class=\"project-purpose\" data-statement-role=\"verified-canonical\" lang=\"\">{}</p>",escape(&purpose.statement)));
        }
        html.push_str(&format!(
            "<details><summary>{}</summary><pre>{}</pre></details>",
            text(r.locale, "Purpose basis", "목적의 근거"),
            escape(&format!("{:?}", u.project_purpose))
        ));
    }
    html.push_str("</section>");
}

pub(super) fn repository_introduction(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    snapshot: bool,
) {
    let answers = volicord_projections::explanation_answers(
        &p.repository_explanations,
        &r.requested_language,
        r.locale.fixed(),
    );
    let introduction = answers.repository_introduction();
    let (introduction, publication) = match introduction {
        Some(unit) => (
            crate::authored_text::code_only(&unit.text),
            answers
                .provenance
                .as_ref()
                .and_then(|p| p.publication_id.as_deref())
                .map(|id| format!(" data-reader-publication=\"{}\"", escape(id)))
                .unwrap_or_default(),
        ),
        None => (
            escape(text(r.locale,"No repository introduction is available in this language. Open the repository explanation for its recorded scope and availability.","이 언어의 저장소 소개를 사용할 수 없습니다. 저장소 설명에서 기록된 범위와 이용 가능 상태를 확인하세요.")),
            String::new(),
        ),
    };
    let target = if snapshot {
        "#repository-explanation".to_owned()
    } else {
        url(r, &ViewerView::RepositoryExplanation)
    };
    html.push_str(&format!("<section class=\"repository-card\"><p class=\"card-topline\">{}</p><h2>{}</h2><p lang=\"{}\"{}>{}</p><div class=\"card-bottom\"><a class=\"button primary repository-reading-link\" href=\"{}\">{} →</a></div></section>",text(r.locale,"Repository explanation","저장소 설명"),text(r.locale,"Repository introduction","저장소 소개"),escape(&content_language_tag(&r.requested_language)),publication,introduction,escape(&target),text(r.locale,"Read repository explanation","저장소 설명 읽기")));
}
fn work_summary(html: &mut String, r: &ViewerRequest, w: &UnderstandingWork, snapshot: bool) {
    let answers = volicord_projections::work_answers(w, &r.requested_language, r.locale.fixed());
    let publication_attributes = answers
        .work_name
        .iter()
        .map(|scope| ("name", scope))
        .chain(answers.work_summary.iter().map(|scope| ("summary", scope)))
        .map(|(name, scope)| {
            format!(
                " data-{name}-state=\"{:?}\" data-{name}-realization=\"{}\"",
                scope.explanation_state,
                scope
                    .provenance
                    .as_ref()
                    .map(|p| p.realization_fingerprint.as_str())
                    .unwrap_or_default()
            )
        })
        .collect::<String>();
    let (title, basis, language) = work_reading_heading(w, r);
    let href = if snapshot {
        format!("#work-{}", w.work_item_id)
    } else {
        url(
            r,
            &ViewerView::Work {
                work: Some(w.work_item_id),
            },
        )
    };
    html.push_str(&format!("<article class=\"work-card\" data-work-id=\"{}\" data-work-state=\"{}\"{}><div class=\"work-card-heading\"><h3 lang=\"{}\" data-title-basis=\"{}\">{}</h3>{}</div>",w.work_item_id,understanding_work_state_key(w.state),publication_attributes,escape(&language),basis,escape(&title),work_state_badge(w.state,r.locale)));
    if let Some(synopsis) = answers.card_summary() {
        html.push_str(&format!("<p class=\"work-summary\" data-question=\"Synopsis\" lang=\"{}\" data-content-language=\"{}\">{}</p>",escape(&content_language_tag(&r.requested_language)),escape(&r.requested_language),crate::authored_text::code_only(&synopsis.text)));
        if answers.card_name().is_none() {
            html.push_str(&format!(
                "<p class=\"content-unavailable\">{}</p>",
                text(
                    r.locale,
                    "Work name production is incomplete.",
                    "작업 이름 생산이 미완료입니다."
                )
            ));
        }
    } else {
        html.push_str(&format!("<p class=\"work-summary content-unavailable\">{}</p>",text(r.locale,
            "Work summary is unavailable. Read the original instructions and available records in Work detail.",
            "작업 요약을 사용할 수 없습니다. 작업 상세에서 원래 지시와 사용 가능한 기록을 읽을 수 있습니다.")));
    }
    if answers.explanation_state != volicord_projections::ExplanationState::Current {
        html.push_str(&format!("<p class=\"content-unavailable\" data-publication-scope=\"article\" data-publication-state=\"{:?}\">{}</p>",answers.explanation_state,text(r.locale,"Technical detail is unavailable; valid card content remains readable.","상세 설명을 사용할 수 없습니다. 유효한 카드 내용은 계속 읽을 수 있습니다.")));
    }
    html.push_str("<div class=\"work-card-footer\">");
    html.push_str(&failed_report_badge(
        r.locale,
        w.work_item_id,
        verification::unresolved_failures(&w.reading.verification_report)
            .map(|check| &check.original),
        None,
    ));
    work_event_times(html, r, w);
    html.push_str(&format!(
        "<a class=\"button secondary card-action\" href=\"{}\">{} →</a></div></article>",
        escape(&href),
        text(r.locale, "Read Work", "작업 읽기")
    ));
}

pub(super) fn work_state_badge(state: UnderstandingWorkState, locale: ViewerLocale) -> String {
    format!("<span class=\"work-badge work-state-badge\" data-state=\"{}\"><span class=\"state-dot\" aria-hidden=\"true\"></span>{}</span>",understanding_work_state_key(state),understanding_work_state_label(state,locale))
}

fn work_event_times(html: &mut String, r: &ViewerRequest, w: &UnderstandingWork) {
    html.push_str("<div class=\"work-dates\">");
    for (label, event, absent) in [
        (
            text(r.locale, "Created", "생성"),
            w.creation_event.as_ref(),
            text(
                r.locale,
                "Original creation history unavailable",
                "최초 생성 이력 확인 불가",
            ),
        ),
        (
            text(r.locale, "Latest work record", "마지막 작업 기록"),
            w.latest_work_record_event.as_ref(),
            text(r.locale, "No Checkpoint recorded", "Checkpoint 기록 없음"),
        ),
    ] {
        html.push_str(&format!("<span class=\"work-date\"><span>{}</span>", label));
        if let Some(event) = event {
            if let Some((instant, calendar)) = observation_time(TimestampMicros::from_unix_micros(
                event.recorded_at_unix_micros,
            )) {
                html.push_str(&format!("<time datetime=\"{}\" data-recorded-at=\"{}\" data-event-kind=\"{}\" data-record-kind=\"{}\" data-record-id=\"{}\" data-revision=\"{}\" title=\"{} @{} · {} · Unix microseconds: {}\">{}</time>",instant,event.recorded_at_unix_micros,event.kind,event.record_kind,escape(&event.record_identity),event.revision,escape(&event.record_identity),event.revision,event.kind,event.recorded_at_unix_micros,calendar));
            } else {
                html.push_str(&format!(
                    "<span class=\"event-absence\">{}</span>",
                    escape(&timestamp_label(
                        TimestampMicros::from_unix_micros(event.recorded_at_unix_micros),
                        r.locale
                    ))
                ));
            }
        } else {
            html.push_str(&format!("<span class=\"event-absence\">{}</span>", absent));
        }
        html.push_str("</span>");
    }
    html.push_str("</div>");
}

/// A permitted authored heading is derived wording, never canonical title
/// authority. Missing headings retain the full Goal and exact basis in detail.
pub(super) fn work_reading_heading(
    w: &UnderstandingWork,
    r: &ViewerRequest,
) -> (String, &'static str, String) {
    let answers = volicord_projections::work_answers(w, &r.requested_language, r.locale.fixed());
    if let Some(title) = answers.card_name() {
        return (
            title.into(),
            "generated-interpretation",
            content_language_tag(&r.requested_language),
        );
    }
    (
        text(r.locale, "Recorded Work", "작업 기록").into(),
        "neutral-label",
        locale_key(r.locale).into(),
    )
}

fn answer_title<'a>(question: &str, locale: ViewerLocale) -> &'a str {
    match question {
        "SectionHeading" | "Narrative" | "FlowStep" => text(locale, "Article", "설명"),
        "ComparisonCondition" => text(locale, "Condition", "조건"),
        "ComparisonResult" => text(locale, "Result", "결과"),
        "Heading" => text(locale, "Work heading · interpretation", "작업 제목 · 해석"),
        "Synopsis" => text(locale, "Synopsis", "요약"),
        "Observation" => text(locale, "Observations", "관측과 범위"),
        "Comparison" => text(locale, "Conditions and outcomes", "조건별 관측"),
        "ReadingPoint" => text(locale, "Read the mechanism", "작동 원리"),
        "Purpose" => text(locale, "Problem", "문제와 요청"),
        "ReportedChange" => text(locale, "Change / investigation", "구조와 동작"),
        "ExpectedEffect" => text(locale, "Expected effect", "기대 효과"),
        "Verification" => text(locale, "Verification", "검증"),
        "NextStep" => text(
            locale,
            "Host interpretation: next steps / uncertainty",
            "호스트 해석: 다음 단계 / 불확실성",
        ),
        "UserRationale" => text(locale, "User rationale", "사용자 이유"),
        "Recommendation" => text(locale, "Agent recommendation basis", "에이전트 권고 근거"),
        "Consequences" => text(locale, "Alternatives / trade-offs", "대안 / 절충"),
        "Applicability" => text(locale, "Applicability", "적용 범위"),
        "Limits" => text(locale, "Remaining uncertainty", "결과를 읽을 때의 한계"),
        _ => text(locale, "Explanation availability", "설명 가용성"),
    }
}
/// Rendering identity is separate from Source/citation authority. In particular,
/// unavailable publications have no provenance but still have a subject and scope.
struct ReaderAnswers<'a> {
    answers: &'a volicord_projections::QuestionAnswers,
    namespace: String,
    subject: String,
    project: ProjectId,
    language: String,
}
impl std::ops::Deref for ReaderAnswers<'_> {
    type Target = volicord_projections::QuestionAnswers;
    fn deref(&self) -> &Self::Target {
        self.answers
    }
}
impl<'a> ReaderAnswers<'a> {
    fn new(
        answers: &'a volicord_projections::QuestionAnswers,
        project: ProjectId,
        subject: &str,
        language: &str,
        scope: &str,
    ) -> Self {
        // A tuple avoids delimiter ambiguity; hashing bounds IDs and excludes
        // hostile strings from HTML control names. Never derive identity from prose.
        let basis = serde_json::json!([
            project.to_string(),
            subject,
            scope,
            language,
            format!("{:?}", answers.explanation_state),
            answers.provenance.as_ref().map(|p| (
                &p.subject,
                &p.publication_id,
                &p.realization_fingerprint
            ))
        ]);
        Self {
            answers,
            namespace: volicord_projections::explanation_text_hash(&basis.to_string())
                .trim_start_matches("sha256:")
                .into(),
            subject: subject.into(),
            project,
            language: language.into(),
        }
    }
    fn publication<'b>(
        &self,
        answers: &'b volicord_projections::QuestionAnswers,
        scope: &str,
    ) -> ReaderAnswers<'b> {
        ReaderAnswers::new(answers, self.project, &self.subject, &self.language, scope)
    }
}
fn reader_claim_anchor(answers: &ReaderAnswers<'_>, index: usize) -> String {
    format!("reader-{}-p{}", answers.namespace, index + 1)
}
fn source_point_anchor(answers: &ReaderAnswers<'_>, unit: usize, citation: usize) -> String {
    format!("{}-c{}", reader_claim_anchor(answers, unit), citation + 1)
}
fn diagram_source_anchor(claim: &str, citation: usize) -> String {
    format!("{claim}-source-c{}", citation + 1)
}
fn reader_citations(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
) {
    reader_citation_actions(html, r, answers, index, false);
}
fn reader_citation_actions(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
    unique: bool,
) {
    let citations = &answers.prose[index].citations;
    let targets = citations
        .iter()
        .enumerate()
        .filter(|(n, c)| !unique || !citations[..*n].contains(c))
        .map(|(n, _)| format!("#{}", source_point_anchor(answers, index, n)))
        .collect::<Vec<_>>();
    let Some(first) = targets.first() else {
        return;
    };
    let base_label = format!(
        "{} · {}",
        text(
            r.locale,
            "Choose an exact range from this explanation's evidence",
            "이 설명의 근거에서 정확한 범위 선택"
        ),
        targets.len()
    );
    html.push_str(&format!("<div class=\"evidence-actions\"><a class=\"evidence-link paragraph-evidence-action\" data-origin=\"{}\" data-citation-targets=\"{}\" href=\"{}\" aria-label=\"{}\">{}</a></div>",reader_claim_anchor(answers,index),escape(&serde_json::to_string(&targets).unwrap_or_default()),escape(first),escape(&base_label),text(r.locale,"Evidence","근거 보기")));
}

fn document_evidence_availability(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
) {
    if answers
        .embedded_source_scope
        .iter()
        .any(|scope| !scope.unavailable_citation_indices.is_empty())
    {
        html.push_str(&format!(
            "<p class=\"document-evidence-availability source-note\"{}>{}</p>",
            publication_scope(answers),
            text(r.locale,
                "Some cited evidence is unavailable. Open Evidence to check which ranges can still be read.",
                "인용 근거 일부를 이용할 수 없습니다. 근거 보기에서 범위별 열람 상태를 확인할 수 있습니다.")
        ));
    }
}

/// Visibility is a reading hierarchy, never a change to admitted dependencies.
/// All units keep their original actions in the deliberate evidence index.
fn reader_inline_citations(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
) {
    if matches!(
        answers.prose[index].question.as_str(),
        "Heading" | "SectionHeading" | "Synopsis"
    ) {
        return;
    }
    reader_citation_actions(html, r, answers, index, true);
}

fn document_anchor(answers: &ReaderAnswers<'_>, section: &str) -> String {
    format!("{}-{section}", reader_claim_anchor(answers, 0))
}
// The browser may learn that an entire publication lost authority while reading
// one citation. Mark all copies of its generated meaning, including closed
// disclosures, independently of sibling Work name/summary publications.
fn publication_scope(answers: &ReaderAnswers<'_>) -> String {
    answers
        .provenance
        .as_ref()
        .and_then(|p| p.publication_id.as_deref())
        .map(|id| format!(" data-reader-publication=\"{}\"", escape(id)))
        .unwrap_or_default()
}
fn reader_unit(html: &mut String, r: &ViewerRequest, answers: &ReaderAnswers<'_>, index: usize) {
    reader_unit_at_level(html, r, answers, index, None, None);
}

fn reader_unit_at_level(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
    heading_level: Option<u8>,
    heading_label: Option<&str>,
) {
    let answer = &answers.prose[index];
    let language = if matches!(&answer.role, volicord_projections::AnswerRole::Unavailable) {
        locale_key(r.locale)
    } else {
        &answers.language
    };
    let outer = if answer.question == "FlowStep" {
        "li"
    } else {
        "div"
    };
    let formatted = if matches!(
        answer.role,
        volicord_projections::AnswerRole::GeneratedInterpretation
    ) && !matches!(
        answer.question.as_str(),
        "Heading" | "Synopsis" | "SectionHeading"
    ) {
        let actions=answer.citations.iter().enumerate().filter(|(_,c)|c.claim_start_byte!=0 || c.claim_end_byte!=answer.text.len()).map(|(n,c)|{
            let target=format!("#{}",source_point_anchor(answers,index,n));
            let claim=answer.text.get(c.claim_start_byte..c.claim_end_byte).unwrap_or("");
            // An explicit cell subclaim can name the purpose. Row-wide claims
            // retain factual file/range labels, never a guessed semantic role.
            let detail=crate::authored_text::evidence_label(claim,&c.locator,c.start_line,c.end_line);
            (c.claim_start_byte,c.claim_end_byte,format!("<a class=\"evidence-link paragraph-evidence-action\" data-origin=\"{}\" data-citation-targets=\"{}\" href=\"{}\">{} · {}</a>",reader_claim_anchor(answers,index),escape(&serde_json::to_string(&vec![&target]).unwrap_or_default()),target,text(r.locale,"Evidence","근거 보기"),escape(&detail)))
        }).collect::<Vec<_>>();
        crate::authored_text::with_actions(&answer.text, r.locale == ViewerLocale::Korean, &actions)
    } else {
        None
    };
    let tag = if answer.question == "SectionHeading" {
        if let Some(level) = heading_level {
            match level {
                3 => "h3",
                4 => "h4",
                _ => "h2",
            }
        } else if answers
            .sections
            .iter()
            .skip(volicord_projections::article_supporting_start(
                &answers.sections,
            ))
            .any(|s| s.heading_index == Some(index))
        {
            "h3"
        } else {
            "h2"
        }
    } else if formatted.is_some() {
        "div"
    } else {
        "p"
    };
    let section_number = answers
        .sections
        .iter()
        .take(volicord_projections::article_supporting_start(
            &answers.sections,
        ))
        .filter(|section| !work_supporting_section(answers, section))
        .filter(|section| section.heading_index.is_some())
        .position(|section| section.heading_index == Some(index))
        .map(|number| format!(" data-section-number=\"{:02}\"", number + 1))
        .unwrap_or_default();
    let content = formatted.unwrap_or_else(|| {
        if let Some(label) = heading_label {
            return escape(label);
        }
        if matches!(
            answer.role,
            volicord_projections::AnswerRole::GeneratedInterpretation
        ) {
            crate::authored_text::inline(&answer.text)
        } else {
            escape(&answer.text)
        }
    });
    html.push_str(&format!(
        "<{outer} class=\"unit\" id=\"{}\" tabindex=\"-1\"{}{}>",
        reader_claim_anchor(answers, index),
        publication_scope(answers),
        section_number
    ));
    if answer.question == "NextStep" {
        html.push_str(&format!(
            "<p class=\"source-note\">{}</p>",
            text(
                r.locale,
                "Next action at publication",
                "설명 게시 당시의 다음 행동"
            )
        ));
    }
    html.push_str(&format!("<{tag} class=\"unit-text\"{} data-question=\"{}\" lang=\"{}\" data-content-language=\"{}\">{}</{tag}>",if heading_level.is_some() && answer.question == "SectionHeading" {" data-toc-entry"} else {""},escape(&answer.question),escape(&content_language_tag(language)),escape(language),content));
    reader_inline_citations(html, r, answers, index);
    html.push_str(&format!("</{outer}>"));
}

/// Diagram selections keep their own return identity while sharing exact unit/citation payloads.
fn diagram_namespace(
    answers: &ReaderAnswers<'_>,
    d: &volicord_projections::GroundedDiagram,
) -> String {
    format!("reader-{}-diagram-{}", answers.namespace, d.id)
}

fn diagram_namespaces(
    answers: &ReaderAnswers<'_>,
    d: &volicord_projections::GroundedDiagram,
) -> Vec<String> {
    let ns = diagram_namespace(answers, d);
    vec![ns]
}

// A detail is an existing directed relationship, never a renderer-inferred
// subsystem, execution trace or reduced overview. Keep its original origin and
// claim; only repeat the admitted endpoints beside the selected wording.
fn diagram_connection_detail(
    html: &mut String,
    r: &ViewerRequest,
    d: &volicord_projections::GroundedDiagram,
    ns: &str,
    id: &str,
    texts: &[&str],
) {
    use volicord_projections::DiagramMeaning;
    let mut group = None;
    let (from, to, label, condition, kind) = match &d.meaning {
        DiagramMeaning::Sequence { groups, .. } => {
            let Some((g, m, gi, mi)) = groups.iter().enumerate().find_map(|(gi, g)| {
                g.messages
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m.id == id)
                    .map(|(mi, m)| (g, m, gi, mi))
            }) else {
                return;
            };
            group = Some((g.order, gi + 1, mi + 1));
            (
                &m.from,
                &m.to,
                &m.label,
                g.condition.as_ref(),
                m.kind.localized_text(r.locale.fixed()),
            )
        }
        DiagramMeaning::Concept { relations, .. }
        | DiagramMeaning::Component { relations, .. }
        | DiagramMeaning::Flowchart { relations, .. }
        | DiagramMeaning::State { relations, .. } => {
            let Some(edge) = relations.iter().find(|edge| edge.id == id) else {
                return;
            };
            (
                &edge.from,
                &edge.to,
                &edge.label,
                edge.condition.as_ref(),
                edge.kind.localized_text(r.locale.fixed()),
            )
        }
    };
    let wording = |label| volicord_projections::diagram_label(label, texts).unwrap_or("");
    html.push_str(&format!(
        "<div class=\"diagram-connection\" data-connection=\"{}\"><p class=\"source-note\">{}</p>",
        escape(id),
        text(
            r.locale,
            "Selected connection from the full figure",
            "전체 도식에서 선택한 연결"
        )
    ));
    if let Some((order, gi, mi)) = group {
        let order = match order {
            volicord_projections::DiagramOrder::Sequential => text(r.locale, "sequential", "순차"),
            volicord_projections::DiagramOrder::Parallel => text(
                r.locale,
                "parallel · no relative order",
                "병렬 · 상대 순서 없음",
            ),
        };
        html.push_str(&format!(
            "<p class=\"connection-order\">{gi}.{mi} · {order}</p>"
        ));
    }
    if let DiagramMeaning::State { owner, .. } = &d.meaning {
        html.push_str(&format!(
            "<p>{} {}</p>",
            text(r.locale, "State owner:", "상태 소유자:"),
            escape(wording(owner))
        ));
    }
    let endpoint = |html: &mut String, node_id: &str| {
        if let Some(node) = d.nodes().iter().find(|n| n.id == node_id) {
            let identifier = node.identifier.as_ref().map(&wording).unwrap_or(node_id);
            html.push_str(&format!("<a class=\"connection-endpoint diagram-text-link\" data-element=\"{ns}-{}\" href=\"#{ns}-{}-claim\"><span>{}</span><small>{} · {}</small></a>",escape(node_id),escape(node_id),escape(wording(&node.label)),escape(identifier),node.kind.localized_text(r.locale.fixed())));
        }
    };
    endpoint(html, from);
    html.push_str(&format!("<div class=\"connection-arrow\" aria-hidden=\"true\">↓</div><p class=\"connection-wording\">{}<small>{}</small></p>",escape(wording(label)),kind));
    if let Some(condition) = condition {
        html.push_str(&format!(
            "<p class=\"connection-condition\">{} {}</p>",
            text(r.locale, "if", "조건:"),
            escape(wording(condition))
        ));
    }
    html.push_str("<div class=\"connection-arrow\" aria-hidden=\"true\">↓</div>");
    endpoint(html, to);
    html.push_str("</div>");
}

fn render_diagrams(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
    snapshot: bool,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    for (ordinal, d) in answers
        .diagrams
        .iter()
        .filter(|d| d.caption_unit == index)
        .enumerate()
    {
        let ns = diagram_namespace(answers, d);
        let title = volicord_projections::diagram_label(&d.title, &texts).unwrap_or("");
        let realization = answers
            .provenance
            .as_ref()
            .map(|p| p.realization_fingerprint.as_str())
            .unwrap_or("");
        html.push_str(&format!("<figure class=\"admitted-diagram\" id=\"{ns}\" tabindex=\"-1\" data-realization=\"{}\" data-semantic-fingerprint=\"{}\" lang=\"{}\"{}><input class=\"native-figure-toggle\" type=\"checkbox\" id=\"{ns}-native-expand\" aria-label=\"{}\"><header class=\"reading-panel-header figure-panel-header\"><strong>{}</strong>{}<label class=\"panel-close native-panel-close\" for=\"{ns}-native-expand\">×</label></header><figcaption>{}</figcaption>",escape(realization),escape(&d.semantic_fingerprint),escape(&content_language_tag(&answers.language)),publication_scope(answers),text(r.locale,"Expand figure","도식 크게 보기"),text(r.locale,"Expanded figure","도식 크게 보기"),if snapshot {String::new()} else {format!("<button class=\"panel-close\" type=\"button\" data-figure-close aria-label=\"{}\">×</button>",text(r.locale,"Close figure","도식 닫기"))},escape(title)));
        let mut visual = String::new();
        visual.push_str(&format!(
            "<div class=\"diagram-full-view\" id=\"{ns}-visual\">"
        ));
        let mut has_graph = false;
        let controls = format!(concat!(
            "<div class=\"diagram-controls\" hidden><details class=\"diagram-movement\"><summary>{}</summary><div>",
            "<button type=\"button\" data-diagram-action=\"left\" aria-label=\"{}\">←</button>",
            "<button type=\"button\" data-diagram-action=\"right\" aria-label=\"{}\">→</button>",
            "<button type=\"button\" data-diagram-action=\"up\" aria-label=\"{}\">↑</button>",
            "<button type=\"button\" data-diagram-action=\"down\" aria-label=\"{}\">↓</button>",
            "<button type=\"button\" data-diagram-action=\"focus\">{}</button></div></details>",
            "<button type=\"button\" data-diagram-action=\"out\" aria-label=\"{}\">−</button>",
            "<button type=\"button\" data-diagram-action=\"in\" aria-label=\"{}\">+</button>",
            "<button type=\"button\" data-diagram-action=\"fit\" aria-label=\"{}\">{}</button>",
            "<button type=\"button\" data-diagram-action=\"reset\">75%</button>",
            "<button type=\"button\" data-diagram-action=\"expand\" aria-controls=\"{}-viewport\" aria-expanded=\"false\">{}</button>",
            "<label class=\"diagram-scale-control\"><input type=\"number\" data-diagram-scale min=\"3\" max=\"200\" step=\"1\" value=\"100\" aria-label=\"{}\"><span aria-hidden=\"true\">%</span></label>",
            "<output class=\"diagram-scale sr-only\" aria-live=\"polite\">100%</output></div>"),
            text(r.locale,"Move","이동"),text(r.locale,"Move left","왼쪽 이동"),text(r.locale,"Move right","오른쪽 이동"),text(r.locale,"Move up","위로 이동"),text(r.locale,"Move down","아래로 이동"),text(r.locale,"Selected relationship","선택 관계"),text(r.locale,"Zoom out","축소"),text(r.locale,"Zoom in","확대"),text(r.locale,"Fit width","가로 맞춤"),text(r.locale,"Width","가로"),ns,"↗",text(r.locale,"Diagram scale in percent","도식 배율 · 퍼센트"));
        if !snapshot {
            visual.push_str(&controls);
        }
        match crate::diagram::svg(
            d,
            &texts,
            &ns,
            &|id, _| format!("{ns}-{id}-claim"),
            r.locale.fixed(),
        ) {
            Ok(svg) => {
                has_graph = true;
                if let Some(node) = d.nodes().first() {
                    let label =
                        volicord_projections::diagram_label(&node.label, &texts).unwrap_or("");
                    html.push_str(&format!(
                            "<p class=\"diagram-start\"><a data-diagram-start data-diagram-target=\"{ns}-{}\" href=\"#{ns}-{}\">{} {}</a></p>",
                            escape(&node.id),
                            escape(&node.id),
                            text(r.locale, "Locate in diagram:", "도식에서 찾기:"),
                            escape(label)
                        ));
                }
                if svg.contains("class=\"connected-overview spatial-world\"") {
                    visual.push_str(&format!(
                        "<fieldset class=\"native-diagram-controls\"><legend>{}</legend>",
                        text(r.locale, "Figure view", "도식 보기")
                    ));
                    for (value, label) in [
                        ("auto", text(r.locale, "Fit width", "가로 맞춤")),
                        ("read", text(r.locale, "Read at 75%", "읽기 75%")),
                        ("full", "100%"),
                    ] {
                        visual.push_str(&format!("<label><input type=\"radio\" name=\"{ns}-native-scale\" data-native-scale=\"{value}\"{}>{label}</label>",if value=="auto" {" checked"} else {""}));
                    }
                    visual.push_str(&format!("<label for=\"{ns}-native-expand\">↗<span class=\"visually-hidden\">{}</span></label></fieldset>",text(r.locale,"Expand figure","도식 크게 보기")));
                }
                visual.push_str(&format!("<div id=\"{ns}-viewport\" class=\"diagram-viewport\" tabindex=\"0\" role=\"region\" aria-label=\"{}\">{svg}</div>",text(r.locale,"Diagram · use arrow keys to scroll; browser zoom is unchanged","도식 · 방향키로 스크롤; 브라우저 확대 기능은 그대로 사용")));
            }
            Err(_) => {
                visual.push_str(&format!(
                    "<p role=\"status\" data-render-failure>{}</p>",
                    text(
                        r.locale,
                        "Diagram rendering failed. Read the admitted text alternative below.",
                        "도식 렌더링에 실패했습니다. 아래 검증된 텍스트 표현을 읽으세요."
                    )
                ));
                if let Ok(value) =
                    volicord_projections::diagram_text_localized(d, &texts, r.locale.fixed())
                {
                    visual.push_str(&format!(
                        "<pre class=\"diagram-text\">{}</pre>",
                        escape(&value)
                    ));
                }
                for (id, _) in crate::diagram::elements(d) {
                    visual.push_str(&format!(
                        "<p><a href=\"#{ns}-{id}-claim\">{}</a></p>",
                        escape(&crate::diagram::element_caption(
                            d,
                            &id,
                            &texts,
                            r.locale.fixed()
                        ))
                    ));
                }
                for (id, _) in crate::diagram::elements(d) {
                    visual.push_str(&format!("<span id=\"{ns}-{id}\" tabindex=\"-1\"></span>"));
                }
            }
        }
        visual.push_str("</div>");
        let mut caption = String::new();
        let caption_open = if ordinal == 0 {
            format!("<div class=\"unit diagram-caption\" id=\"{}\" tabindex=\"-1\"><p class=\"unit-text\" data-question=\"{}\" lang=\"{}\" data-content-language=\"{}\">",reader_claim_anchor(answers,index),escape(&answers.prose[index].question),escape(&content_language_tag(&answers.language)),escape(&answers.language))
        } else {
            "<div class=\"diagram-caption\"><p>".into()
        };
        if ordinal == 0 {
            caption.push_str(&format!(
                "{caption_open}{}</p>",
                escape(texts.get(d.caption_unit).copied().unwrap_or(""))
            ));
            reader_citations(&mut caption, r, answers, d.caption_unit);
            caption.push_str("</div>");
        } else {
            caption.push_str(&format!(
                "<p class=\"shared-diagram-basis\"><a href=\"#{}\">{}</a></p>",
                reader_claim_anchor(answers, index),
                text(
                    r.locale,
                    "Shared basis and limits for these figures",
                    "이 도식들이 공유하는 근거와 한계"
                )
            ));
        }
        html.push_str(&caption);
        if let Ok(reading) =
            volicord_projections::diagram_reading_text_localized(d, &texts, r.locale.fixed())
        {
            html.push_str(&format!(
                "<div class=\"diagram-narrow-reading\"><pre>{}</pre></div>",
                escape(&reading)
            ));
        }
        if has_graph {
            html.push_str(&format!(
                "<label class=\"diagram-visibility\"><input type=\"checkbox\" data-diagram-visibility aria-controls=\"{ns}-visual\"><span>{}</span></label>",
                text(r.locale,"Show graphical diagram","그래픽 도식 보기")
            ));
        }
        html.push_str(&visual);
        html.push_str("<div class=\"diagram-claims\">");
        let connections = match &d.meaning {
            volicord_projections::DiagramMeaning::Sequence { groups, .. } => groups
                .iter()
                .flat_map(|g| g.messages.iter().map(|m| m.id.as_str()))
                .collect::<Vec<_>>(),
            volicord_projections::DiagramMeaning::Concept { relations, .. }
            | volicord_projections::DiagramMeaning::Component { relations, .. }
            | volicord_projections::DiagramMeaning::Flowchart { relations, .. }
            | volicord_projections::DiagramMeaning::State { relations, .. } => {
                relations.iter().map(|e| e.id.as_str()).collect()
            }
        };
        for ns in diagram_namespaces(answers, d) {
            for (id, label) in crate::diagram::elements(d) {
                let origin = format!("{ns}-{id}");
                let claim = format!("{origin}-claim");
                let selected = volicord_projections::diagram_label(label, &texts).unwrap_or("");
                let unit = &answers.prose[label.unit];
                let position = connections.iter().position(|edge| *edge == id);
                html.push_str(&format!("<section class=\"diagram-claim\" id=\"{claim}\" tabindex=\"-1\" data-element=\"{origin}\" data-unit=\"{}\"><header class=\"diagram-claim-header\"><h3>{}</h3><a class=\"diagram-return\" href=\"#{origin}\">{}</a></header><p class=\"diagram-selected-label\">{}</p>",label.unit,escape(&crate::diagram::element_caption(d,&id,&texts,r.locale.fixed())),text(r.locale,"Return to figure","도식으로 돌아가기"),escape(selected)));
                if let Some(position) = position {
                    html.push_str(&format!("<nav class=\"connection-navigation\" aria-label=\"{}\"><span>{} {} / {}</span>",text(r.locale,"Figure connections","도식의 연결"),text(r.locale,"Connection","연결"),position+1,connections.len()));
                    for (other, title) in [
                        (
                            position.checked_sub(1),
                            text(r.locale, "Previous connection", "이전 연결"),
                        ),
                        (
                            (position + 1 < connections.len()).then_some(position + 1),
                            text(r.locale, "Next connection", "다음 연결"),
                        ),
                    ] {
                        if let Some(other) = other {
                            let next = escape(connections[other]);
                            let direction = if other < position { "previous" } else { "next" };
                            html.push_str(&format!("<a class=\"button secondary diagram-text-link\" data-description-step=\"{direction}\" data-element=\"{ns}-{next}\" href=\"#{ns}-{next}-claim\">{title}</a>"));
                        }
                    }
                    html.push_str("</nav>");
                }
                diagram_connection_detail(html, r, d, &ns, &id, &texts);
                let original = text(
                    r.locale,
                    "Original claim and material qualification",
                    "원래 주장과 중요한 조건",
                );
                if unit.text.trim() == texts.get(d.caption_unit).copied().unwrap_or("").trim() {
                    // The full claim and its citation stay reachable. In the element
                    // view give the selected span priority over a shared caption.
                    let bound = unit
                        .text
                        .get(label.start_byte..label.end_byte)
                        .unwrap_or("")
                        .trim();
                    if !bound.is_empty() && bound != unit.text.trim() && bound != selected.trim() {
                        html.push_str(&format!(
                            "<p class=\"diagram-claim-context\">{}</p>",
                            escape(bound)
                        ));
                    }
                    html.push_str(&format!("<details class=\"diagram-claim-context raw-disclosure\"><summary>{}</summary><p>{}</p></details>",escape(original),escape(&unit.text)));
                } else {
                    html.push_str(&format!("<div class=\"diagram-claim-context\"><p class=\"source-note\">{}</p><p>{}</p></div>",escape(original),escape(&unit.text)));
                }
                html.push_str("<div class=\"evidence-actions\">");
                let covering = unit
                    .citations
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        c.claim_start_byte <= label.start_byte && c.claim_end_byte >= label.end_byte
                    })
                    .collect::<Vec<_>>();
                let targets = covering
                    .iter()
                    .map(|(n, _)| format!("#{}", diagram_source_anchor(&claim, *n)))
                    .collect::<Vec<_>>();
                if let Some(first) = targets.first() {
                    html.push_str(&format!("<a class=\"evidence-link paragraph-evidence-action\" data-origin=\"{claim}\" data-citation-targets=\"{}\" href=\"{}\" aria-label=\"{} · {}\">{}</a>",escape(&serde_json::to_string(&targets).unwrap_or_default()),escape(first),text(r.locale,"Choose an exact range for the selected element","선택한 요소의 정확한 근거 범위 선택"),targets.len(),text(r.locale,"Evidence","근거 보기")));
                }
                html.push_str("</div></section>");
            }
        }
        html.push_str("</div>");
        html.push_str("</figure>");
    }
}

fn diagram_source_returns(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    unit: usize,
    citation: usize,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let c = &answers.prose[unit].citations[citation];
    let mut links = String::new();
    for d in &answers.diagrams {
        for ns in diagram_namespaces(answers, d) {
            for (id, _) in crate::diagram::elements(d).into_iter().filter(|(_, l)| {
                l.unit == unit
                    && c.claim_start_byte <= l.start_byte
                    && c.claim_end_byte >= l.end_byte
            }) {
                links.push_str(&format!(
                    "<li><a class=\"button secondary\" href=\"#{ns}-{id}-claim\">{}</a></li>",
                    escape(&crate::diagram::element_caption(
                        d,
                        &id,
                        &texts,
                        r.locale.fixed()
                    ))
                ));
            }
        }
    }
    if !links.is_empty() {
        html.push_str(&format!("<details class=\"diagram-return-index\"><summary>{}</summary><ul>{links}</ul></details>",text(r.locale,"Diagram return positions · browser Back also returns to the selected claim","도식 복귀 위치 · 브라우저 뒤로 가기로 선택한 설명에 돌아갈 수도 있습니다")));
    }
}

/// Reuse only the admitted heading in this publication, with its content language.
fn evidence_question(r: &ViewerRequest, answers: &ReaderAnswers<'_>) -> String {
    answers
        .prose
        .iter()
        .find(|unit| unit.question == "Heading")
        .map(|unit| {
            format!(
                "{} · <span lang=\"{}\">{}</span>",
                text(r.locale, "Reading question", "확인할 질문"),
                escape(&content_language_tag(
                    answers
                        .provenance
                        .as_ref()
                        .map_or("", |p| p.language.as_str())
                )),
                escape(&unit.text)
            )
        })
        .unwrap_or_else(|| {
            text(
                r.locale,
                "Evidence for this explanation",
                "이 설명을 확인하는 근거",
            )
            .into()
        })
}

/// A fragment binds one citation to an origin; its presentation is shared by
/// every range of that origin. Neither the context nor its bytes grant access.
fn diagram_source_origins(
    html: &mut String,
    answers: &ReaderAnswers<'_>,
    unit: usize,
    citation: usize,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let c = &answers.prose[unit].citations[citation];
    let point = source_point_anchor(answers, unit, citation);
    for d in &answers.diagrams {
        for ns in diagram_namespaces(answers, d) {
            for (id, label) in crate::diagram::elements(d).into_iter().filter(|(_, l)| {
                l.unit == unit
                    && c.claim_start_byte <= l.start_byte
                    && c.claim_end_byte >= l.end_byte
            }) {
                let claim = format!("{ns}-{id}-claim");
                let alias = diagram_source_anchor(&claim, citation);
                let body_context =
                    Some(volicord_projections::diagram_label(label, &texts).unwrap_or(""))
                        != answers.prose[unit]
                            .text
                            .get(c.claim_start_byte..c.claim_end_byte);
                // Retain both native fragment interfaces, without duplicating
                // headers, wording, range menus or styles for the second alias.
                for suffix in ["", "-shared-code"] {
                    html.push_str(&format!("<span class=\"source-origin-target\" id=\"{alias}{suffix}\" data-selected-point=\"{point}\" data-origin=\"{claim}\" data-citation-index=\"{citation}\" data-body-context=\"{body_context}\" tabindex=\"-1\"></span>"));
                }
            }
        }
    }
}

fn diagram_source_contexts(
    html: &mut String,
    styles: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let language = content_language_tag(
        answers
            .provenance
            .as_ref()
            .map_or("", |p| p.language.as_str()),
    );
    for n in 0..answers
        .prose
        .iter()
        .map(|p| p.citations.len())
        .max()
        .unwrap_or(0)
    {
        styles.push_str(&format!(".appendix:has(.source-origin-target[data-citation-index=\"{n}\"]:target) .native-range-links [data-citation-index=\"{n}\"]{{background:var(--wash);color:var(--strong)}}"));
    }
    for d in &answers.diagrams {
        for ns in diagram_namespaces(answers, d) {
            for (id, label) in crate::diagram::elements(d) {
                let covering = answers.prose[label.unit]
                    .citations
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        c.claim_start_byte <= label.start_byte && c.claim_end_byte >= label.end_byte
                    })
                    .collect::<Vec<_>>();
                if covering.is_empty() {
                    continue;
                }
                let element = format!("{ns}-{id}");
                let claim = format!("{element}-claim");
                let context = format!("{claim}-evidence-context");
                let wording = volicord_projections::diagram_label(label, &texts).unwrap_or("");
                let caption = crate::diagram::element_caption(d, &id, &texts, r.locale.fixed());
                html.push_str(&format!("<section class=\"source-origin-context\" id=\"{context}\"{}><div class=\"point-bar reading-panel-header\"><strong>{}</strong><a class=\"return panel-close\" href=\"#{element}\" aria-label=\"{}\">×</a></div><p class=\"point-title\">{}</p><h2 class=\"evidence-claim\" lang=\"{language}\">{}</h2><p class=\"evidence-selection-context\">{}</p>",publication_scope(answers),text(r.locale,"Evidence","근거"),text(r.locale,"Return to explanation","설명으로 돌아가기"),evidence_question(r,answers),escape(wording),escape(&caption)));
                if covering.len() > 1 {
                    html.push_str(&format!("<details class=\"native-range-selector\"><summary>{} · {}</summary><nav class=\"native-range-links\">",text(r.locale,"Choose evidence range","근거 범위 선택"),covering.len()));
                    for (n, other) in &covering {
                        let alias = diagram_source_anchor(&claim, *n);
                        html.push_str(&format!(
                            "<a href=\"#{alias}\" data-citation-index=\"{n}\">{}:{}–{}</a>",
                            escape(&other.locator),
                            other.start_line,
                            other.end_line
                        ));
                    }
                    html.push_str("</nav></details>");
                }
                html.push_str("</section>");
                // Match the immutable origin, independently of which citation
                // fragment (or retained shared-code alias) selected it.
                styles.push_str(&format!("body:not([data-reader-enhanced=true]) .appendix:has([data-origin=\"{claim}\"]:target)>[id=\"{context}\"]{{display:block}}body:not([data-reader-enhanced=true]):has([data-origin=\"{claim}\"]:target,[id=\"{element}\"]:target) [id=\"{claim}\"]{{display:block}}"));
            }
        }
    }
}

fn render_article_sections<'a>(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    sections: impl IntoIterator<Item = &'a ArticleSection>,
    work: bool,
    snapshot: bool,
    heading_level: Option<u8>,
) {
    for section in sections {
        let role = match section.layer {
            ArticleLayer::Article => "",
            ArticleLayer::Verification => " verification-reading",
            ArticleLayer::Limits => " limits-section",
        };
        html.push_str(&format!("<section class=\"article-section{role}\">"));
        if let Some(index) = section.heading_index {
            let authored = answers.prose[index].text.trim();
            let parent = text(r.locale, "Verification and limits", "검증과 한계");
            let heading_label = if heading_level.is_some() && authored.eq_ignore_ascii_case(parent)
            {
                match section.layer {
                    ArticleLayer::Verification => {
                        Some(text(r.locale, "Verification report", "검증 보고"))
                    }
                    ArticleLayer::Limits => Some(text(r.locale, "Explanation limits", "설명 한계")),
                    ArticleLayer::Article => None,
                }
            } else {
                None
            };
            reader_unit_at_level(html, r, answers, index, heading_level, heading_label);
        }
        let mut flow_open = false;
        for &index in &section.unit_indices {
            let answer = &answers.prose[index];
            if answer.question != "FlowStep" && flow_open {
                html.push_str("</ol>");
                flow_open = false;
            }
            if answer.question == "FlowStep" && !flow_open {
                html.push_str("<ol class=\"article-flow\">");
                flow_open = true;
            }
            let is_caption = answers.diagrams.iter().any(|d| d.caption_unit == index);
            if !is_caption {
                reader_unit(html, r, answers, index);
            } else if answer.question == "FlowStep" {
                html.push_str("<li>");
            }
            render_diagrams(html, r, answers, index, snapshot);
            if is_caption && answer.question == "FlowStep" {
                html.push_str("</li>");
            }
        }
        if flow_open {
            html.push_str("</ol>");
        }
        // Keep supporting-record navigation with its last authored role, whether
        // that role is inline or in the trailing checks group. Never duplicate prose.
        for (question, target, en, ko) in [
            (
                "Verification",
                "verification-originals",
                "Inspect original verification records",
                "검증 원문에서 개별 기록 확인",
            ),
            (
                "Limits",
                "limit-originals-content",
                "Inspect recorded limitation originals",
                "기록된 한계 원문 확인",
            ),
        ] {
            if work
                && answers
                    .prose
                    .iter()
                    .rposition(|a| a.question == question)
                    .is_some_and(|index| section.unit_indices.contains(&index))
            {
                html.push_str(&format!("<p class=\"verification-records-return\"><a class=\"evidence-link\" href=\"#{}\">{}</a></p>",
                    document_anchor(answers,target),text(r.locale,en,ko)));
            }
        }
        html.push_str("</section>");
    }
}
fn render_card_publication(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    scope: &str,
) {
    if answers.provenance.is_none() {
        html.push_str(&format!("<p class=\"publication-unavailable source-note\" data-publication-scope=\"{scope}\" data-publication-state=\"{:?}\">{}</p>",answers.explanation_state,
            text(r.locale,"Work summary is unavailable.","작업 요약을 사용할 수 없습니다.")));
        return;
    }
    html.push_str(&format!("<section class=\"work-publication\" data-publication-scope=\"{scope}\" data-publication-state=\"{:?}\"><p class=\"eyebrow\">{}</p>",answers.explanation_state,text(r.locale,"Work summary","작업 요약")));
    for index in 0..answers.prose.len() {
        reader_unit(html, r, answers, index);
    }
    html.push_str(&format!(
        "<details class=\"publication-evidence raw-disclosure\"><summary>{}</summary>",
        text(r.locale, "Original record data", "원문 데이터")
    ));
    for index in 0..answers.prose.len() {
        reader_citations(html, r, answers, index);
    }
    html.push_str(&format!(
        "<pre>{}</pre></details>",
        escape(&format!("{:?}", answers.provenance))
    ));
    explanation_diagnostic(html, r, answers);
    html.push_str("</section>");
}
pub(super) fn render_answers(
    html: &mut String,
    r: &ViewerRequest,
    answers: &volicord_projections::QuestionAnswers,
    work: Option<&UnderstandingWork>,
    snapshot: bool,
) {
    render_document(
        html,
        r,
        answers,
        work,
        None,
        DocumentAttachments::default(),
        snapshot,
    );
}
#[derive(Default)]
struct DocumentAttachments<'a> {
    records: &'a str,
    related: &'a str,
    work_has_delegated_response: bool,
}

fn render_document(
    html: &mut String,
    r: &ViewerRequest,
    answers: &volicord_projections::QuestionAnswers,
    work: Option<&UnderstandingWork>,
    decision: Option<&volicord_projections::UnderstandingDecision>,
    attachments: DocumentAttachments<'_>,
    snapshot: bool,
) {
    let subject = work
        .map(|w| format!("work:{}", w.work_item_id))
        .or_else(|| decision.map(|d| format!("decision:{}", d.decision.decision_id)))
        .unwrap_or_else(|| "repository".into());
    let answers = ReaderAnswers::new(
        answers,
        r.project_id,
        &subject,
        &r.requested_language,
        "article",
    );
    render_document_body(html, r, &answers, work, decision, attachments, snapshot);
}

fn work_supporting_section(answers: &ReaderAnswers<'_>, section: &ArticleSection) -> bool {
    use volicord_projections::ExplanationSubject;
    matches!(
        answers.provenance.as_ref().map(|p| p.subject),
        Some(ExplanationSubject::Work(_))
    ) && section.layer != ArticleLayer::Article
}

fn render_document_body(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
    decision: Option<&volicord_projections::UnderstandingDecision>,
    attachments: DocumentAttachments<'_>,
    snapshot: bool,
) {
    let grouped = decision.is_none();
    let (reading_sections, supporting_sections) = split_document_sections(answers);
    let current = answers.provenance.is_some();
    let (back_view, back_id, back_label, kind) = if work.is_some() {
        (
            r.view.list_return(),
            "works",
            text(r.locale, "← Work list", "← 작업 목록"),
            text(r.locale, "WORK DOCUMENT", "작업 문서"),
        )
    } else if decision.is_some() {
        (
            r.view.clone(),
            "works",
            text(r.locale, "← Work", "← 작업"),
            text(r.locale, "DECISION DOCUMENT", "판단 문서"),
        )
    } else {
        (
            ViewerView::Overview,
            "overview",
            text(r.locale, "← Overview", "← 개요"),
            text(r.locale, "REPOSITORY DOCUMENT", "저장소 문서"),
        )
    };
    let article_start = html.len();
    let article_attributes = format!(
        "{}{}",
        if grouped {
            " data-reading-layout=\"grouped\""
        } else {
            ""
        },
        work.map(|w| format!(
            " data-work-layout=\"grouped\" data-work-id=\"{}\" data-work-state=\"{}\"",
            w.work_item_id,
            understanding_work_state_key(w.state)
        ))
        .unwrap_or_default()
    );
    html.push_str(&format!("<article class=\"doc\"{}><p class=\"breadcrumb\"><a href=\"{}\">{}</a></p>{}<header class=\"doc-head\">{}",
        article_attributes,
        if snapshot { format!("#{back_id}") } else {
            let mut target=url(r,&back_view);
            if let ViewerView::WorkContext {work,..}=&r.view { if !target.contains("work=") { target.push_str(&format!("#row-{work}")); } }
            escape(&target)
        }, back_label, if grouped {"<section class=\"work-reading-group\" data-reading-group=\"work\">"} else {""}, if decision.is_some() {format!("<p class=\"eyebrow\">{kind} · {}</p>",text(r.locale,"interpretation and observations","해석과 관측"))} else {String::new()}));
    if let Some(name) = answers
        .work_name
        .as_ref()
        .filter(|name| name.provenance.is_some())
    {
        let provenance = name.provenance.as_ref();
        html.push_str(&format!("<h1 data-title-basis=\"generated-interpretation\" data-publication-scope=\"name\" data-realization=\"{}\" lang=\"{}\">{}</h1>",provenance.map(|p| p.realization_fingerprint.as_str()).unwrap_or_default(),escape(&content_language_tag(&r.requested_language)),escape(name.reading_title().unwrap_or_default())));
    } else if let Some((index, title)) = answers
        .prose
        .iter()
        .enumerate()
        .find(|(_, a)| a.question == "Heading")
    {
        html.push_str(&format!("<div id=\"{}\" tabindex=\"-1\"{}><h1 data-title-basis=\"generated-interpretation\" data-question=\"Heading\" lang=\"{}\" data-content-language=\"{}\">{}</h1></div>",reader_claim_anchor(answers,index),publication_scope(answers),escape(&content_language_tag(&r.requested_language)),escape(&r.requested_language),escape(&title.text)));
        reader_inline_citations(html, r, answers, index);
    } else {
        html.push_str(&format!(
            "<h1 data-title-basis=\"neutral-label\" lang=\"{}\">{}</h1>",
            locale_key(r.locale),
            if work.is_some() {
                text(r.locale, "Recorded Work", "작업 기록")
            } else if decision.is_some() {
                text(r.locale, "Recorded Decision", "결정 기록")
            } else {
                text(r.locale, "Repository explanation", "저장소 설명")
            }
        ));
    }

    let followup = work.and_then(|w| {
        let publication = answers
            .provenance
            .as_ref()
            .or_else(|| answers.work_summary.as_ref()?.provenance.as_ref())?;
        w.reading
            .verification_report
            .latest_scoped_check_after(publication.generated_at_unix_micros)
    });
    if followup.is_some() {
        html.push_str(&format!(
            "<p class=\"source-note\">{}</p>",
            text(r.locale, "Published explanation", "게시 당시 설명")
        ));
    }
    for (index, lead) in answers
        .prose
        .iter()
        .enumerate()
        .filter(|(_, a)| a.question == "Synopsis")
    {
        html.push_str(&format!("<div id=\"{}\" tabindex=\"-1\"{}><p class=\"lead\" data-question=\"Synopsis\" lang=\"{}\" data-content-language=\"{}\">{}</p></div>",reader_claim_anchor(answers,index),publication_scope(answers),escape(&content_language_tag(&r.requested_language)),escape(&r.requested_language),crate::authored_text::inline(&lead.text)));
        reader_inline_citations(html, r, answers, index);
    }
    // The independent summary remains useful when detail is unavailable. In a
    // current article it is inspection material, not a second competing lead.
    if !current {
        if let Some(summary) = &answers.work_summary {
            render_card_publication(html, r, &answers.publication(summary, "summary"), "summary");
        }
    }
    if let Some(w) = work {
        if let Some(check) = followup {
            verification::render_followup(html, r, answers, check);
        }
        render_work_metadata(html, r, answers, w, snapshot);
    } else if decision.is_none() {
        render_publication_metadata(html, r, answers, snapshot, false);
    } else {
        render_applicability(html, r, answers, snapshot, true);
    }
    if let Some(d) = decision {
        render_response_origin(html, r, d.decision.response_origin);
        html.push_str(&format!("<p class=\"lead\" data-statement-role=\"verified-canonical\">{}</p><p class=\"record-strip\">{}</p>", escape(&decision_choice_attribution(&d.decision, r.locale)), brief_decision_state_label(d.decision.state, r.locale)));
    }
    html.push_str("</header>");
    if let Some(w) = work {
        if attachments.work_has_delegated_response {
            html.push_str(&format!(
                "<p class=\"source-note\" data-work-response-origin=\"delegated_test_operator\">{}</p>",
                text(r.locale, "This Work includes a response attributed to a delegated test operator within the campaign.",
                    "이 작업에는 캠페인 범위 안에서 위임받은 테스트 운영자의 응답으로 기록된 선택이 포함됩니다.")
            ));
        }
        render_work_situation(html, r, answers, w);
    }
    opening_context(html, r, answers, work, decision);
    explanation_diagnostic(html, r, answers);
    document_evidence_availability(html, r, answers);
    if grouped {
        html.push_str(&format!("<h2 class=\"reading-group-heading\" data-toc-group-heading id=\"{}\" tabindex=\"-1\">{}</h2>",document_anchor(answers,"reading"),if work.is_some() {text(r.locale,"Work explanation","작업 설명")} else {text(r.locale,"Repository explanation","저장소 설명")}));
    }
    html.push_str(&format!(
        "<div id=\"{}\" class=\"work-section-stack\" tabindex=\"-1\">",
        document_anchor(answers, if grouped { "reading-body" } else { "reading" })
    ));
    if !current {
        for (index, _) in answers
            .prose
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.question == "ExplanationAvailability")
        {
            reader_unit(html, r, answers, index);
        }
        if let Some(result) = work
            .and_then(|w| w.reading.answers.result.as_ref())
            .and_then(|r| r.original_text.as_ref())
        {
            html.push_str(&format!("<details class=\"recorded-reading\"><summary>{}</summary><blockquote lang=\"\">{}</blockquote></details>",
                text(r.locale,"Original recorded result · quotation", "원래 기록된 결과 · 인용"),escape(result)));
        }
    }
    render_article_sections(
        html,
        r,
        answers,
        reading_sections,
        work.is_some(),
        snapshot,
        grouped.then_some(3),
    );
    html.push_str("</div>");
    if !attachments.related.is_empty() {
        let label = if decision.is_some() {
            text(r.locale, "Related Work", "관련 작업")
        } else {
            related_decisions_and_learning_label(r.locale)
        };
        if grouped {
            html.push_str(&format!("</section><section class=\"work-reading-group\" data-reading-group=\"decisions\" id=\"{}\" tabindex=\"-1\" aria-label=\"{label}\">",document_anchor(answers,"decisions")));
        }
        html.push_str("<section class=\"reading-section related-decisions\">");
        html.push_str(&format!(
            "<h2 class=\"reading-group-heading\" data-toc-group-heading>{label}</h2>"
        ));
        html.push_str(attachments.related);
        html.push_str("</section>");
    }
    if grouped {
        html.push_str(&format!("</section><section class=\"work-reading-group\" data-reading-group=\"checks\" id=\"{}\" tabindex=\"-1\" aria-label=\"{}\"><h2 class=\"reading-group-heading\" data-toc-group-heading>{}</h2>",document_anchor(answers,"checks"),text(r.locale,"Verification and limits","검증과 한계"),text(r.locale,"Verification and limits","검증과 한계")));
    }
    render_document_checks(
        html,
        r,
        answers,
        work,
        decision,
        &supporting_sections,
        snapshot,
    );
    if grouped {
        html.push_str(&format!("</section><section class=\"work-reading-group\" data-reading-group=\"records\" id=\"{}\" tabindex=\"-1\" aria-label=\"{}\"><h2 class=\"reading-group-heading\" data-toc-group-heading>{}</h2>",document_anchor(answers,"records"),text(r.locale,"Original records and evidence","원문과 근거"),text(r.locale,"Original records and evidence","원문과 근거")));
    } else {
        html.push_str("<div class=\"audit\">");
    }
    render_document_records(
        html,
        r,
        answers,
        work,
        attachments.records,
        grouped,
        snapshot,
    );
    html.push_str(if grouped {
        "</section></article>"
    } else {
        "</div></article>"
    });
    insert_contents(html, article_start, r, answers, grouped, work.is_some());
    if work.is_some()
        && html[article_start..].contains(crate::authored_text::DECISION_REFERENCE_MARKER)
    {
        let article = html.split_off(article_start);
        html.push_str(&crate::authored_text::resolve_decision_links(
            &article, r.locale, true,
        ));
    }
    // Every Source pane is a sibling of the reading article. On narrow
    // screens the article becomes inert while its selected pane is open.
    // This includes independently admitted summaries in the header or audit.
    if let Some(summary) = &answers.work_summary {
        render_source_excerpts(html, r, &answers.publication(summary, "summary"), snapshot);
    }
    render_source_excerpts(html, r, answers, snapshot);
}

fn split_document_sections<'a>(
    answers: &'a ReaderAnswers<'_>,
) -> (Vec<&'a ArticleSection>, Vec<&'a ArticleSection>) {
    let supporting_start = volicord_projections::article_supporting_start(&answers.sections);
    // Keep the admitted sections in order and retain their original unit indices.
    let mut reading = Vec::new();
    let mut supporting = Vec::new();
    for (index, section) in answers.sections.iter().enumerate() {
        if index < supporting_start && !work_supporting_section(answers, section) {
            reading.push(section);
        } else {
            supporting.push(section);
        }
    }
    (reading, supporting)
}

fn render_work_situation(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    w: &UnderstandingWork,
) {
    let earlier_completed = w
        .reading
        .states
        .iter()
        .any(|s| s.work_state == WorkState::Completed);
    let state_label = understanding_work_state_label(w.state, r.locale);
    let statement = if r.locale == ViewerLocale::Korean {
        format!(
            "{}최신 작업 기록의 상태는 {state_label}입니다.",
            if earlier_completed && w.state != UnderstandingWorkState::Completed {
                "이전에 완료로 기록된 이력이 있으며, "
            } else {
                ""
            }
        )
    } else if earlier_completed && w.state != UnderstandingWorkState::Completed {
        format!(
            "An earlier work record says completed; the latest recorded state is {state_label}."
        )
    } else {
        format!("The latest recorded Work state is {state_label}.")
    };
    html.push_str(&format!(
        "<p class=\"work-situation\" data-statement-role=\"deterministic-derived\">{}",
        escape(&statement)
    ));
    if w.reading
        .answers
        .acceptance
        .as_ref()
        .is_none_or(|s| s.user_acceptance.state == UserAcceptanceState::NotRequested)
    {
        html.push_str(text(
            r.locale,
            " User acceptance is not recorded.",
            " 사용자 수락은 기록되지 않았습니다.",
        ));
    }
    if let Some((index, _)) = answers
        .prose
        .iter()
        .enumerate()
        .find(|(_, unit)| unit.question == "NextStep")
    {
        html.push_str(&format!(
            " <a href=\"#{}\">{}</a>",
            reader_claim_anchor(answers, index),
            text(
                r.locale,
                "Next action at publication",
                "설명 게시 당시의 다음 행동"
            )
        ));
    }
    html.push_str("</p>");
}

fn render_document_checks(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
    decision: Option<&volicord_projections::UnderstandingDecision>,
    supporting_sections: &[&ArticleSection],
    snapshot: bool,
) {
    let grouped = decision.is_none();
    let has_verification = work.is_some()
        || answers
            .sections
            .iter()
            .any(|s| s.layer == volicord_projections::ArticleLayer::Verification);
    let authored_verification = answers.prose.iter().any(|a| a.question == "Verification");
    if let Some(work) = work {
        verification::render_pass_comparison_limits(
            html,
            r,
            answers,
            &work.reading.verification_report,
            has_current_failure_notice(answers, Some(work)),
        );
    }
    if let Some(d) = decision {
        render_recorded_choice(html, r, answers, d);
    }
    let mut offset = 0;
    let mut verification_groups = 0;
    let mut limit_groups = 0;
    while offset < supporting_sections.len() {
        let layer = supporting_sections[offset].layer;
        let end = supporting_sections[offset..]
            .iter()
            .position(|s| s.layer != layer)
            .map_or(supporting_sections.len(), |n| offset + n);
        let (class, anchor, title, count) = match layer {
            ArticleLayer::Verification => {
                verification_groups += 1;
                (
                    "verification-reading",
                    "verification",
                    text(r.locale, "Verification report", "검증 보고"),
                    verification_groups,
                )
            }
            ArticleLayer::Limits => {
                limit_groups += 1;
                (
                    "limits-section",
                    "limits",
                    text(r.locale, "Explanation limits", "설명 한계"),
                    limit_groups,
                )
            }
            ArticleLayer::Article => {
                render_article_sections(
                    html,
                    r,
                    answers,
                    supporting_sections[offset..end].iter().copied(),
                    work.is_some(),
                    snapshot,
                    grouped.then_some(3),
                );
                offset = end;
                continue;
            }
        };
        let anchor = if count == 1 {
            anchor.to_owned()
        } else {
            format!("{anchor}-{count}")
        };
        let level = if grouped { 3 } else { 2 };
        let authored_heading = supporting_sections[offset].heading_index.is_some();
        html.push_str(&format!(
            "<section class=\"reading-section {class}\" id=\"{}\" tabindex=\"-1\">",
            document_anchor(answers, &anchor)
        ));
        if !authored_heading {
            html.push_str(&format!(
                "<h{level} class=\"reading-layer-heading\"{}>{title}</h{level}>",
                if grouped { " data-toc-entry" } else { "" }
            ));
        }
        render_article_sections(
            html,
            r,
            answers,
            supporting_sections[offset..end].iter().copied(),
            work.is_some(),
            snapshot,
            grouped.then_some(if authored_heading { 3 } else { 4 }),
        );
        html.push_str("</section>");
        offset = end;
    }
    if has_verification && !authored_verification {
        let level = if grouped { 3 } else { 2 };
        html.push_str(&format!("<section class=\"reading-section verification-reading\" id=\"{}\" tabindex=\"-1\"><h{level} class=\"reading-layer-heading\"{}>{}</h{level}>", document_anchor(answers,"verification"),if grouped{" data-toc-entry"}else{""},text(r.locale,"Verification report","검증 보고")));
        if let Some(w) = work {
            verification::render_digest(html, r, answers, &w.reading.verification_report);
            html.push_str(&format!("<p class=\"verification-records-return\"><a class=\"evidence-link paragraph-evidence-action\" href=\"#{}\">{}</a></p>",document_anchor(answers,"verification-originals"),text(r.locale,"Inspect original verification records","검증 원문에서 개별 기록 확인")));
        }
        html.push_str("</section>");
    }
    if grouped && !has_verification && !authored_verification {
        html.push_str(&format!("<p class=\"reading-group-empty\">{}</p>",text(r.locale,"No separate verification explanation or report is recorded in this section. This does not establish that checks ran or passed.","이 영역에 별도의 검증 설명이나 보고가 기록되지 않았습니다. 검사를 실행했거나 통과했다는 뜻은 아닙니다.")));
    }
    if grouped && limit_groups == 0 {
        html.push_str(&format!(
            "<p class=\"reading-group-empty\">{} <a href=\"#{}\">{}</a></p>",
            text(
                r.locale,
                "For evidence availability and the recorded scope of this explanation, see",
                "근거의 이용 가능 상태와 이 설명의 기록된 범위는"
            ),
            document_anchor(answers, "records"),
            text(
                r.locale,
                "Original records and evidence",
                "원문과 근거에서 확인하세요"
            )
        ));
    }
}

fn render_work_metadata(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    w: &UnderstandingWork,
    snapshot: bool,
) {
    html.push_str(&format!(
        "<details class=\"record-box work-metadata\"><summary>{}<span class=\"work-metadata-preview\"><span class=\"sr-only\">{} </span>{} · <span class=\"sr-only\">{} </span>{}</span></summary><div class=\"reader-metadata-groups\">",
        text(r.locale, "Work and publication details", "작업과 게시 상세"),
        text(r.locale, "Recorded Work state", "기록된 작업 상태"),
        understanding_work_state_label(w.state, r.locale),
        text(r.locale, "Explanation state", "설명 상태"),
        publication_state_label(r.locale, answers.explanation_state)
    ));
    html.push_str(&format!("<section class=\"reader-metadata-group\" data-metadata-group=\"work\" aria-label=\"{}\"><p class=\"metadata-heading\">{}</p>",text(r.locale,"Work record","작업 기록"),text(r.locale,"Work record","작업 기록")));
    html.push_str(&format!(
        "<p class=\"record-strip\"><span class=\"record-status-label sr-only\">{}</span><span class=\"work-badge work-state-badge\" data-state=\"{}\"><svg class=\"work-record-icon\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M9 4H5v17h14V4h-4M9 3h6v4H9zM8 12h8m-8 4h6\"/></svg>{}</span>",
        text(r.locale, "Recorded state", "기록된 상태"),
        understanding_work_state_key(w.state),
        understanding_work_state_label(w.state, r.locale)
    ));
    html.push_str(&failed_report_badge(
        r.locale,
        w.work_item_id,
        verification::unresolved_failures(&w.reading.verification_report)
            .map(|check| &check.original),
        Some(&format!("#{}", document_anchor(answers, "checks"))),
    ));
    html.push_str("</p>");
    work_event_times(html, r, w);
    html.push_str(&format!(
        "<p class=\"work-identifier\"><span>{}</span> <code>{}</code></p>",
        text(r.locale, "Work ID", "작업 ID"),
        w.work_item_id
    ));
    html.push_str("</section>");
    html.push_str(&format!("<section class=\"reader-metadata-group\" data-metadata-group=\"publication\" aria-label=\"{}\"><p class=\"metadata-heading\">{}</p>",text(r.locale,"Explanation and repository","설명과 저장소"),text(r.locale,"Explanation and repository","설명과 저장소")));
    render_applicability(html, r, answers, snapshot, true);
    html.push_str("</section></div></details>");
}

fn render_publication_metadata(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    snapshot: bool,
    related_decision: bool,
) {
    let preview_publication = answers
        .provenance
        .as_ref()
        .and_then(|p| p.publication_id.as_deref())
        .map(|id| format!(" data-metadata-preview-publication=\"{}\"", escape(id)))
        .unwrap_or_default();
    html.push_str(&format!(
        "<details class=\"record-box publication-metadata\"><summary><span class=\"metadata-summary\"><span>{}</span><span class=\"publication-metadata-preview\"{preview_publication}><span class=\"sr-only\">{} </span>{} · <span class=\"sr-only\">{} </span><span data-preview-comparison>{}</span></span></span></summary>",
        text(r.locale, "Explanation and repository status", "설명과 저장소 상태"),
        text(r.locale, "Explanation state", "설명 상태"),
        publication_state_label(r.locale, answers.explanation_state),
        text(r.locale, "Repository comparison", "저장소 비교"),
        repository_comparison_label(r.locale, answers.applicability.repository_comparison)
    ));
    render_applicability(html, r, answers, snapshot, false);
    if related_decision {
        html.push_str(&format!("<p class=\"decision-state-note\">{}</p>",text(r.locale,"Decision applicability describes the recorded choice; repository comparison describes the explanation’s code basis. These are independent states.","결정 적용 상태는 기록된 선택의 효력을, 저장소 비교 상태는 설명의 코드 기준을 나타냅니다. 두 상태는 서로 별개입니다.")));
    }
    html.push_str("</details>");
}

fn render_document_records(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
    records: &str,
    grouped: bool,
    snapshot: bool,
) {
    let current = answers.provenance.is_some();
    if let Some(w) = work {
        html.push_str(&format!("<details class=\"record-box\"><summary>{}</summary><div id=\"{}\" tabindex=\"-1\"><blockquote class=\"goal\" lang=\"\" data-statement-role=\"verified-canonical\">{}</blockquote><details class=\"raw-disclosure\"><summary>{}</summary><pre>{}</pre></details></div></details>",text(r.locale,"Original instructions","원래 지시"),document_anchor(answers,"original"),escape(w.reading.goal.original_text.as_deref().unwrap_or(&w.title)),text(r.locale,"Original record data","원문 데이터"),escape(&format!("{:?}",w.reading.goal.basis))));
    }
    html.push_str(&format!(
        "<details class=\"record-box\"><summary>{}</summary><div id=\"{}\" tabindex=\"-1\">",
        text(r.locale, "Full evidence", "전체 근거"),
        document_anchor(answers, "audit")
    ));
    if current && grouped {
        html.push_str(&format!("<details class=\"record-category\" id=\"{}\"{}><summary>{}</summary><p class=\"record-intro\">{}</p>",document_anchor(answers,"editorial-basis"),publication_scope(answers),text(r.locale,"Editorial basis","편집 근거"),text(r.locale,"Host-authored interpretation of the retained original records and cited Source ranges. Its bindings do not independently establish semantic accuracy.","보존된 원래 기록과 인용 Source 범위를 호스트가 해석한 설명입니다. 근거 연결만으로 의미 정확성이 독립적으로 확립되지는 않습니다.")));
        if let Some(w) = work {
            html.push_str(&format!("<details class=\"editorial-original\"><summary>{}</summary><blockquote lang=\"\">{}</blockquote></details>",text(r.locale,"Original instructions","원래 지시"),escape(w.reading.goal.original_text.as_deref().unwrap_or(&w.title))));
        }
        html.push_str(&format!(
            "<details class=\"editorial-original\"><summary>{}</summary>",
            text(
                r.locale,
                "Admitted title and introduction",
                "발행된 제목과 도입문"
            )
        ));
        for (index, unit) in answers
            .prose
            .iter()
            .enumerate()
            .filter(|(_, u)| matches!(u.question.as_str(), "Heading" | "Synopsis"))
        {
            html.push_str(&format!(
                "<p class=\"editorial-quote\" lang=\"{}\">{}</p><p><a href=\"#{}\">{}</a></p>",
                escape(&content_language_tag(&answers.language)),
                escape(&unit.text),
                reader_claim_anchor(answers, index),
                if unit.question == "Heading" {
                    text(
                        r.locale,
                        "Read the admitted title in context",
                        "발행된 제목을 문맥에서 읽기",
                    )
                } else {
                    text(
                        r.locale,
                        "Read the admitted lead in context",
                        "발행된 도입문을 문맥에서 읽기",
                    )
                }
            ));
        }
        html.push_str("</details></details>");
    }
    if current {
        if let Some(summary) = &answers.work_summary {
            html.push_str(&format!(
                "<details class=\"record-category\" id=\"{}\"><summary>{}</summary>",
                document_anchor(answers, "summary-basis"),
                text(r.locale, "Summary basis", "요약 근거")
            ));
            render_card_publication(html, r, &answers.publication(summary, "summary"), "summary");
            html.push_str("</details>");
        }
    }
    render_evidence_index(html, r, answers);
    render_source_scope(html, r, answers, snapshot);
    html.push_str(&format!(
        "<details class=\"record-category\"><summary>{}</summary>",
        text(r.locale, "Publication provenance", "발행 정보")
    ));
    for (scoped, label) in answers
        .work_name
        .iter()
        .map(|p| {
            (
                p,
                text(r.locale, "Work name publication", "작업 이름 발행 정보"),
            )
        })
        .chain(answers.work_summary.iter().map(|p| {
            (
                p,
                text(r.locale, "Work summary publication", "작업 요약 발행 정보"),
            )
        }))
    {
        html.push_str(&format!("<details class=\"raw-disclosure\"><summary>{label}</summary><pre class=\"publication-provenance\">{}</pre></details>",escape(&format!("{:?}",scoped.provenance))));
    }
    if let Some(provenance) = &answers.provenance {
        repository_boundaries(html, r, answers, provenance);
        html.push_str(&format!("<p>{}</p><details class=\"raw-disclosure\"><summary>{}</summary><pre>{}</pre></details>",text(r.locale,"Host interpretation; semantic accuracy has not been independently established.","호스트 해석입니다. 의미 정확성은 독립적으로 확인되지 않았습니다."),text(r.locale,"Article publication provenance","작업 설명 발행 정보"),escape(&format!("{provenance:?}"))));
    }
    html.push_str("</details>");
    html.push_str(&format!("<details class=\"record-category\"><summary>{}</summary><div class=\"record-facts\" data-record-subject=\"{}\" data-statement-role=\"deterministic-derived\">",text(r.locale,"Record state and supporting limits","기록 상태와 근거 한계"),escape(&answers.subject)));
    for fact in answers.facts.iter().filter(|f| {
        work.is_none()
            || !current
            || f.question == "VerificationState"
                && work.is_some_and(|w| w.reading.verification_report.checks.is_empty())
            || !matches!(
                f.question.as_str(),
                "RecordedLimits"
                    | "SourceEvidenceGap"
                    | "VerificationReportSummary"
                    | "VerificationState"
                    | "HistoricalVerification"
                    | "VerificationObservation"
            )
    }) {
        html.push_str(&format!(
            "<p data-question=\"{}\">{}</p>",
            escape(&fact.question),
            escape(&fact.text)
        ));
    }
    if let Some(w) = work {
        html.push_str(&format!("<details class=\"raw-disclosure\"><summary>{}</summary><pre>{}</pre></details>",text(r.locale,"Original Work record","작업 기록 원문"),escape(&format!("Work: {}\nGoal basis: {:?}\nchanges: {:?}\nCheckpoints: {:?}\nDecisions: {:?}\nQuestions: {:?}\nresult: {:?}\nnext step: {:?}",w.work_item_id,w.reading.goal.basis,w.reading.changes,w.checkpoint_ids,w.decision_ids,w.open_question_ids,w.reading.answers.result,w.reading.next_step))));
    }
    html.push_str(records);
    html.push_str("</div></details>");
    html.push_str("</div></details>");
    if let Some(w) = work {
        html.push_str(&format!(
            "<details class=\"record-box\"><summary>{}</summary>",
            text(r.locale, "Recorded history", "기록의 흐름")
        ));
        work_timeline::render(html, r, answers, w);
        html.push_str(&format!(
            "<details class=\"state-observations\"><summary>{}</summary>",
            text(r.locale, "Original state observations", "상태 관측 원문")
        ));
        for state in &w.reading.states {
            html.push_str(&format!("<details class=\"state-observation\"><summary>{} · {}</summary><pre>{}</pre></details>",timestamp_label(state.observed_at,r.locale),work_state_label(state.work_state,r.locale),escape(&format!("{state:?}"))));
        }
        html.push_str("</details></details>");
        html.push_str(&format!(
            "<details class=\"record-box\"><summary>{}</summary><div id=\"{}\" tabindex=\"-1\">",
            text(r.locale, "Verification originals", "검증 원문"),
            document_anchor(answers, "verification-originals")
        ));
        html.push_str(&format!("<details id=\"{}\"><summary>{}</summary><div class=\"limit-original-body\" id=\"{}\" tabindex=\"-1\">",document_anchor(answers,"limit-originals"),text(r.locale,"Recorded limitation originals","기록된 한계 원문"),document_anchor(answers,"limit-originals-content")));
        for fact in answers
            .facts
            .iter()
            .filter(|f| f.question == "RecordedLimits")
        {
            html.push_str(&format!("<p>{}</p>", escape(&fact.text)));
        }
        for fact in answers
            .facts
            .iter()
            .filter(|f| f.question == "SourceEvidenceGap")
        {
            reading_warning(
                html,
                r,
                "source",
                "note",
                text(
                    r.locale,
                    "Supporting record Source gap",
                    "원래 기록의 Source 한계",
                ),
                &fact.text,
            );
        }
        html.push_str("</div></details>");
        render_verification(html, r, answers, &w.reading.verification_report, snapshot);
        html.push_str(&format!("<details id=\"{}\" data-verification-work=\"{}\"><summary>{}</summary><pre>{}</pre></details>",document_anchor(answers,"full-verification"),w.work_item_id,text(r.locale,"Complete verification read model (JSON)","전체 검증 읽기 모델 (JSON)"),escape(&serde_json::to_string_pretty(&w.reading.verification_report).unwrap_or_default())));

        html.push_str("</div></details>");
    }
}

/// Reads the actual rendered heading sequence, retaining existing publication anchors.
/// Escaped text is already safe HTML. No heading is omitted for length or count.
fn insert_contents(
    html: &mut String,
    start: usize,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    grouped: bool,
    work: bool,
) {
    let mut article = html[start..].to_owned();
    let mut entries = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = article[cursor..].find("<h") {
        let at = cursor + relative;
        let level = article.as_bytes().get(at + 2).copied().unwrap_or(b'0');
        if !matches!(level, b'2' | b'3') {
            cursor = at + 2;
            continue;
        }
        let Some(open_end) = article[at..].find('>').map(|n| at + n) else {
            break;
        };
        if article[at..open_end].contains("data-toc-group-heading") {
            cursor = open_end + 1;
            continue;
        }
        if grouped && level != b'2' && !article[at..open_end].contains("data-toc-entry") {
            cursor = open_end + 1;
            continue;
        }
        let close = format!("</h{}>", char::from(level));
        let Some(end) = article[open_end + 1..]
            .find(&close)
            .map(|n| open_end + 1 + n)
        else {
            break;
        };
        // Do not turn headings inside supporting disclosures or selected figure
        // detail into a second index. Their visible summary is the navigation.
        let prefix = &article[..at];
        let in_details = prefix.matches("<details").count() > prefix.matches("</details>").count();
        let selected = prefix
            .rfind("<section class=\"diagram-claim\"")
            .is_some_and(|n| n > prefix.rfind("</section>").unwrap_or(0));
        let heading_attributes = &article[at..open_end];
        let explicit_target = heading_attributes
            .split("data-toc-target=\"")
            .nth(1)
            .and_then(|value| value.split('"').next())
            .map(str::to_owned);
        if (in_details && explicit_target.is_none()) || selected {
            cursor = end + close.len();
            continue;
        }
        let heading_body = &article[open_end + 1..end];
        // Related cards start with their title span. Reuse
        // that complete span so denial also clears its copy in the Work outline;
        // the separately recorded state is not part of the generated label.
        let title = if explicit_target.is_some() {
            heading_body.find("</span>").map_or_else(
                || heading_body.to_owned(),
                |end| heading_body[..end + "</span>".len()].to_owned(),
            )
        } else {
            heading_body.to_owned()
        };
        let id = explicit_target.clone().unwrap_or_else(|| {
            format!(
                "{}-heading-{}",
                document_anchor(answers, "contents"),
                entries.len() + 1
            )
        });
        let group = if grouped {
            prefix
                .rsplit_once("data-reading-group=\"")
                .and_then(|(_, value)| value.split('"').next())
                .unwrap_or("work")
                .to_owned()
        } else {
            "work".into()
        };
        let attributes = if explicit_target.is_some() {
            String::new()
        } else {
            format!(" id=\"{id}\" tabindex=\"-1\"")
        };
        article.insert_str(at + 3, &attributes);
        cursor = end + close.len() + attributes.len();
        entries.push((id, title, level, group));
    }
    if entries.is_empty() && (!grouped || !work) {
        return;
    }
    let entry_cue = if grouped {
        if work {
            text(r.locale, "Work explanation", "작업 설명")
        } else {
            text(r.locale, "Repository explanation", "저장소 설명")
        }
    } else {
        text(r.locale, "On this page", "이 문서의 내용")
    };
    let mut contents = format!("<details class=\"document-nav\"{}{}><summary><span class=\"toc-label\">{}</span><span class=\"toc-cue\">{entry_cue}</span><span class=\"toc-position\"></span><span aria-hidden=\"true\">⌄</span></summary><nav aria-label=\"{}\">",publication_scope(answers),if grouped {" data-overflow=\"true\""} else {""},text(r.locale,"Contents","목차"),text(r.locale,"Current document contents","현재 문서 목차"));
    let groups = if grouped {
        let mut groups = vec![(
            "work",
            if work {
                text(r.locale, "Work explanation", "작업 설명")
            } else {
                text(r.locale, "Repository explanation", "저장소 설명")
            },
        )];
        if article.contains("data-reading-group=\"decisions\"") {
            groups.push(("decisions", related_decisions_and_learning_label(r.locale)));
        }
        if article.contains("data-reading-group=\"checks\"") {
            groups.push((
                "checks",
                text(r.locale, "Verification and limits", "검증과 한계"),
            ));
        }
        groups
    } else {
        vec![("work", text(r.locale, "This document", "이 문서"))]
    };
    for (group, label) in groups {
        let target = document_anchor(answers, if group == "work" { "reading" } else { group });
        let caption = if grouped && article.contains(&format!("id=\"{target}\"")) {
            format!("<a href=\"#{target}\">{label}</a>")
        } else {
            label.to_owned()
        };
        contents.push_str(&format!(
            "{}<span class=\"toc-caption\">{caption}</span><ol class=\"toc-primary\">",
            if grouped {
                format!("<div class=\"work-toc-group\" data-toc-group=\"{group}\">")
            } else {
                String::new()
            }
        ));
        for (number, (id, title, level, _)) in entries.iter().filter(|e| e.3 == group).enumerate() {
            let number = if !grouped || group == "work" {
                format!("<span class=\"toc-number\">{:02}</span>", number + 1)
            } else {
                String::new()
            };
            contents.push_str(&format!(
                "<li data-level=\"{}\"><a href=\"#{id}\">{number}<span>{title}</span></a></li>",
                char::from(*level)
            ));
        }
        contents.push_str(if grouped { "</ol></div>" } else { "</ol>" });
    }
    if grouped {
        let label = text(r.locale, "Original records and evidence", "원문과 근거");
        let target = document_anchor(answers, "records");
        let caption = if article.contains(&format!("id=\"{target}\"")) {
            format!("<a href=\"#{target}\">{label}</a>")
        } else {
            label.into()
        };
        contents.push_str(&format!("<div class=\"work-toc-group\" data-toc-group=\"records\"><span class=\"toc-caption\">{caption}</span><ol class=\"toc-records\">"));
        for (section, label) in [
            (
                "original",
                text(r.locale, "Original instructions", "원래 지시"),
            ),
            ("audit", text(r.locale, "Full evidence", "전체 근거")),
            (
                "timeline",
                text(r.locale, "Recorded history", "기록의 흐름"),
            ),
            (
                "verification-originals",
                text(r.locale, "Verification originals", "검증 원문"),
            ),
        ] {
            if !work && section != "audit" {
                continue;
            }
            contents.push_str(&format!(
                "<li><a href=\"#{}\"><span>{label}</span></a></li>",
                document_anchor(answers, section)
            ));
        }
        contents.push_str("</ol></div>");
    }
    contents.push_str("</nav></details>");
    if let Some(body) = article.find('>') {
        article.insert_str(body + 1, &contents);
    }
    html.truncate(start);
    html.push_str(&article);
}

fn render_evidence_index(html: &mut String, r: &ViewerRequest, answers: &ReaderAnswers<'_>) {
    html.push_str(&format!("<details class=\"reading-section evidence-index\" id=\"{}\" tabindex=\"-1\"{}><summary>{}</summary><p class=\"source-note\">{}</p>",
        document_anchor(answers,"evidence-index"),publication_scope(answers),text(r.locale,"Evidence index", "근거 색인"),
        text(r.locale,"Start with the statement you want to check. Source ranges show observed bytes; original records show what was reported or chosen. Neither alone verifies every interpretation.",
            "확인할 문장에서 시작하세요. Source 범위는 관측된 바이트를, 원래 기록은 보고되거나 선택된 내용을 보여 줍니다. 어느 쪽도 그 자체로 모든 해석을 검증하지는 않습니다.")));
    // The independently admitted Work name is the shared list/detail title.
    // Keep the article's own heading and exact claim anchor deliberately readable
    // without presenting a competing title or changing either publication basis.
    if answers.card_name().is_some() {
        if let Some((index, title)) = answers
            .prose
            .iter()
            .enumerate()
            .find(|(_, a)| a.question == "Heading")
        {
            html.push_str(&format!("<div class=\"article-heading-original\" id=\"{}\" tabindex=\"-1\"{}><p class=\"source-note\">{}</p><p data-question=\"Heading\" lang=\"{}\">{}</p></div>",reader_claim_anchor(answers,index),publication_scope(answers),text(r.locale,"Original article heading","설명 원래 제목"),escape(&content_language_tag(&r.requested_language)),escape(&title.text)));
            reader_inline_citations(html, r, answers, index);
        }
    }
    if answers.evidence_index.is_empty() {
        html.push_str(&format!("<p>{}</p>",text(r.locale,"No admitted article claims are available to index. Original records remain inspectable.", "색인할 수 있는 유효한 설명 문장이 없습니다. 원래 기록은 검사할 수 있습니다.")));
    }
    for entry in &answers.evidence_index {
        let Some(unit) = answers.prose.get(entry.unit_index) else {
            continue;
        };
        let preview: String = unit.text.chars().take(160).collect();
        let section = answers.sections.iter().find(|s| {
            s.heading_index == Some(entry.unit_index) || s.unit_indices.contains(&entry.unit_index)
        });
        let section_name = section
            .and_then(|s| s.heading_index)
            .map(|i| answers.prose[i].text.as_str())
            .unwrap_or_else(|| match section.map(|s| s.layer) {
                Some(ArticleLayer::Verification) => text(r.locale, "Verification", "검증"),
                Some(ArticleLayer::Limits) => text(r.locale, "Limitations", "한계"),
                _ => text(r.locale, "Article statement", "설명 문장"),
            });
        html.push_str(&format!("<details class=\"record-box evidence-entry record-item\"><summary><span><small>{}</small><span>{}{}</span></span></summary><a class=\"button\" href=\"#{}\">{}</a>",
            escape(section_name),escape(&preview),if preview.len()<unit.text.len(){"…"}else{""},
            reader_claim_anchor(answers,entry.unit_index),text(r.locale,"Read this statement in context", "문맥에서 이 문장 읽기")));
        if !entry.citations.is_empty() {
            reader_citations(html, r, answers, entry.unit_index);
        }
        if let Some(provenance) = &answers.provenance {
            html.push_str("<ul class=\"evidence-records\">");
            for evidence in provenance
                .evidence
                .iter()
                .filter(|e| entry.evidence_keys.contains(&e.key))
            {
                let label = match evidence.record_kind.as_str() {
                    "context_item" => {
                        text(r.locale, "Original context / request", "원래 맥락 / 요청")
                    }
                    "checkpoint" => text(r.locale, "Recorded work observation", "기록된 작업 관측"),
                    "decision" => text(
                        r.locale,
                        "Recorded choice or recommendation",
                        "기록된 선택·권고",
                    ),
                    "question" => text(
                        r.locale,
                        "Recorded question and alternatives",
                        "기록된 질문·대안",
                    ),
                    _ => text(r.locale, "Prepared supporting record", "준비된 근거 기록"),
                };
                html.push_str(&format!("<li><a href=\"#{}\">{} · {}</a><details><summary>{}</summary><p>{} {}@{} · {}</p></details></li>",
                    document_anchor(answers,"audit"),label,escape(&evidence.field),text(r.locale,"Exact reference", "정확한 참조"),escape(&evidence.record_kind),escape(&evidence.identity),evidence.revision,escape(&evidence.key)));
            }
            html.push_str("</ul>");
        }
        html.push_str("</details>");
    }
    html.push_str("</details>");
}

fn render_source_scope(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    snapshot: bool,
) {
    let scope = answers.source_reading_scope(snapshot);
    if scope.is_empty() {
        return;
    }
    html.push_str(&format!("<details class=\"code-reading-scope\"><summary>{}</summary><p>{}</p><ul>",
        text(r.locale,"Included code windows", "포함된 코드 범위"),
        if snapshot { text(r.locale,"Offline verification covers only claims with all cited windows included below. Other supporting ranges are omitted; this file cannot retrieve them or compare with a current repository.","오프라인에서는 아래 모든 인용 범위가 포함된 주장만 코드로 확인할 수 있습니다. 나머지 근거 범위는 생략되었으며, 이 파일에서 가져오거나 현재 저장소와 비교할 수 없습니다.") }
        else { text(r.locale,"Complete windows are included for the claims below. Remaining permitted ranges can be read through their exact Source actions.","아래 주장에는 완전한 코드 범위를 포함했습니다. 나머지 허용된 범위는 각 Source 동작으로 읽을 수 있습니다.") }));
    for claim in scope {
        let complete = claim.state == volicord_projections::SourceWindowState::Complete;
        let state = match claim.state {
            volicord_projections::SourceWindowState::Complete => "complete",
            volicord_projections::SourceWindowState::InitialOmission => "initial_omission",
            volicord_projections::SourceWindowState::OfflineOmission => "offline_omission",
            volicord_projections::SourceWindowState::Unavailable => "unavailable",
        };
        html.push_str(&format!("<li data-source-window-state=\"{state}\" data-unit=\"{}\"><a href=\"#{}\">{} {}</a> · {}<ul>",claim.unit_index,
            reader_claim_anchor(answers,claim.unit_index),text(r.locale,"Claim","주장"),claim.unit_index+1,
            if complete {text(r.locale,"All cited code included","모든 인용 코드 포함")} else if !claim.unavailable_citation_indices.is_empty() {text(r.locale,"Some evidence bodies are unavailable","일부 근거 본문 이용 불가")} else {text(r.locale,"Supporting code omitted","근거 코드 일부 생략")}));
        for (n, c) in answers.prose[claim.unit_index].citations.iter().enumerate() {
            html.push_str(&format!(
                "<li><a href=\"#{}\">{}:{}–{}</a> · {}</li>",
                source_point_anchor(answers, claim.unit_index, n),
                escape(&c.locator),
                c.start_line,
                c.end_line,
                if claim.included_citation_indices.contains(&n) {
                    text(r.locale, "complete window", "완전한 범위")
                } else if let Some(status) = answers
                    .applicability
                    .source_ranges
                    .iter()
                    .find(|r| r.citation == *c && !r.available)
                {
                    range_limitation_label(r.locale, status.limitation)
                } else {
                    text(r.locale, "omitted", "생략")
                }
            ));
        }
        html.push_str("</ul></li>");
    }
    html.push_str("</ul></details>");
}

#[path = "work_timeline.rs"]
mod work_timeline;

#[path = "reading_verification.rs"]
mod verification;
use verification::render_verification;

fn repository_boundaries(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    provenance: &volicord_projections::ExplanationProvenance,
) {
    if !matches!(
        provenance.subject,
        volicord_projections::ExplanationSubject::Repository(_)
    ) {
        return;
    }
    let Some(basis) = provenance
        .evidence
        .iter()
        .find(|e| e.key == "repository_basis")
    else {
        return;
    };
    html.push_str(&format!(
        "<details id=\"{}\"><summary>{}</summary>",
        document_anchor(answers, "scope"),
        text(
            r.locale,
            "Included, excluded and unexamined boundaries",
            "포함·제외·미조사 경계"
        )
    ));
    for (key, label) in [
        (
            "included_areas",
            text(
                r.locale,
                "Included inventory (not all explained)",
                "포함된 목록 (모든 항목을 설명한 것은 아님)",
            ),
        ),
        (
            "excluded_areas",
            text(r.locale, "Excluded / unexamined", "제외 / 미조사"),
        ),
        (
            "unavailable_areas",
            text(r.locale, "Unavailable / unexamined", "이용 불가 / 미조사"),
        ),
    ] {
        heading(html, 3, label);
        let summary = &basis.content["repository"][key];
        let count = summary["area_count"].as_u64().map_or_else(
            || text(r.locale, "unknown", "미확인").into(),
            |v| v.to_string(),
        );
        html.push_str(&format!(
            "<p>{}: {}</p>",
            text(r.locale, "Recorded boundaries", "기록된 경계"),
            escape(&count)
        ));
    }
    html.push_str(&format!("<p>{}</p><code>{}</code>",text(r.locale,
        "Full inventory and coverage path lists are not embedded. Exact snapshot-bound details remain available outside Viewer:",
        "전체 inventory와 coverage 경로 목록은 포함하지 않습니다. 정확한 snapshot의 상세 정보는 Viewer 밖에서 확인할 수 있습니다:"),
        escape(basis.content["scope_detail"]["command"].as_str().unwrap_or("repository explain evidence"))));
    html.push_str("</details>");
}

fn reading_warning(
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
fn reading_notice(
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

fn has_current_failure_notice(
    answers: &ReaderAnswers<'_>,
    work: Option<&UnderstandingWork>,
) -> bool {
    answers.cautions.iter().any(|caution| {
        caution.kind == volicord_projections::ReadingCautionKind::FailedCheck
            && !work.is_some_and(|work| {
                let report = &work.reading.verification_report;
                report.checks.iter().any(|check| {
                    Some(&check.original) == caution.checkpoint.as_ref()
                        && verification::historical_check(check, report)
                })
            })
    })
}

fn opening_context(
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
    if has_current_failure_notice(answers, work) {
        let mut actions = String::new();
        let pass_alongside_failure = work.is_some_and(|w| {
            verification::has_pass_alongside_unresolved_failure(&w.reading.verification_report)
        });
        let completed = work.is_some_and(|w| w.state == UnderstandingWorkState::Completed);
        if let Some(w) = work {
            let keys = verification::unresolved_failures(&w.reading.verification_report)
                .map(|check| failed_report_key(&check.original))
                .collect::<Vec<_>>()
                .join(" ");
            html.push_str(&format!(
                "<div data-failure-notice-work=\"{}\" data-failure-keys=\"{}\">",
                w.work_item_id,
                escape(&keys)
            ));
            let unresolved = w
                .reading
                .verification_report
                .checks
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.reported_state == volicord_projections::ReportedCheckState::Failed
                        && !verification::historical_check(c, &w.reading.verification_report)
                })
                .collect::<Vec<_>>();
            actions.push_str(&format!("<div class=\"notice-actions failure-check-links\"><details class=\"notice-report-picker\"><summary class=\"inspection-action\">{}</summary><div class=\"notice-report-options\">",text(r.locale,"Inspect failed reports","실패 보고 확인")));
            for (_, check) in unresolved.iter().filter(|(index, _)| *index < 64) {
                let target = verification::check_anchor(answers, check);
                let name = match &check.intended_check {
                    volicord_projections::EvidenceDetail::Observed(name)
                        if !name.trim().is_empty() =>
                    {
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
                            actions.push_str(&format!("<small>{} {omitted} {}</small>",text(r.locale,"Excerpt;","발췌 ·"),text(r.locale,"characters omitted; inspect this report for the complete original","자 생략 · 이 보고에서 전체 원문 확인")));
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
            let outside = unresolved.iter().filter(|(index, _)| *index >= 64).count();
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
            verification::render_linked_passing_retests(
                &mut actions,
                r,
                answers,
                &w.reading.verification_report,
            );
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

fn pass_with_unresolved_failure(locale: ViewerLocale) -> &'static str {
    text(locale,
        "This Work also has passing reports. The record does not establish a comparable passing retest for every failed report listed here.",
        "이 작업에는 통과 보고도 있습니다. 확인 목록의 각 실패 보고에 대해 비교 가능한 재검증에서 통과했는지는 기록상 확인되지 않았습니다.")
}

fn limitation_label(
    locale: ViewerLocale,
    reason: Option<volicord_projections::ExplanationFailureReason>,
) -> &'static str {
    use volicord_projections::ExplanationFailureReason as F;
    match reason {
        Some(F::Changed) => text(
            locale,
            "The explanation basis changed; the article cannot be shown as current.",
            "설명의 근거가 변경되어 현재 유효한 글로 표시할 수 없습니다.",
        ),
        Some(F::Expired) => text(
            locale,
            "This publication expired and cannot be read. Independent available records remain readable.",
            "설명 자체의 보존 기간이 만료되어 읽을 수 없습니다. 독립적으로 이용 가능한 기록은 계속 읽을 수 있습니다.",
        ),
        Some(F::Deleted) => text(
            locale,
            "The publication or a required Source was deleted.",
            "설명 또는 필수 Source가 삭제되었습니다.",
        ),
        Some(F::Withheld) => text(
            locale,
            "Content is withheld by the forgetting barrier.",
            "기록 삭제의 읽기 차단으로 내용을 보류했습니다.",
        ),
        Some(F::ComparisonUnavailable) => text(
            locale,
            "A current repository comparison is unavailable; no current-code claim is shown.",
            "현재 저장소와 비교할 수 없어 현재 코드에 관한 주장을 표시하지 않습니다.",
        ),
        Some(F::Missing) => text(
            locale,
            "No interpretation is recorded in this language.",
            "이 언어로 기록된 해석이 없습니다.",
        ),
        Some(F::Corrupt) => text(
            locale,
            "Retained content is corrupt.",
            "보존된 내용이 손상되었습니다.",
        ),
        Some(F::Unsupported) => text(
            locale,
            "The retained format is unsupported.",
            "보존 형식을 지원하지 않습니다.",
        ),
        _ => text(
            locale,
            "A required dependency is unavailable. Independent recorded facts remain readable.",
            "필수 근거를 이용할 수 없습니다. 독립적인 기록된 사실은 계속 읽을 수 있습니다.",
        ),
    }
}

fn range_limitation_label(
    locale: ViewerLocale,
    reason: Option<volicord_projections::ExplanationFailureReason>,
) -> &'static str {
    if reason == Some(volicord_projections::ExplanationFailureReason::Expired) {
        text(
            locale,
            "This evidence range expired. The retained explanation remains readable on its original basis.",
            "이 근거 범위의 보존 기간이 만료되었습니다. 보존된 설명은 작성 당시 근거로 계속 읽을 수 있습니다.",
        )
    } else {
        limitation_label(locale, reason)
    }
}

fn comparison_label(
    locale: ViewerLocale,
    snapshot: bool,
    state: volicord_projections::RepositoryComparisonState,
) -> &'static str {
    use volicord_projections::RepositoryComparisonState as C;
    match (snapshot, state) {
        (true, C::VerifiedAtRead) => text(
            locale,
            "Local repository matched at the recorded comparison time below; this file performs no current or remote check.",
            "아래 기록된 비교 시각에 로컬 저장소가 일치했습니다. 이 파일은 현재 상태나 원격 최신성을 검사하지 않습니다.",
        ),
        (false, C::VerifiedAtRead) => text(
            locale,
            "Explained snapshot matched the local repository at this read. Remote freshness was not checked.",
            "설명한 스냅샷이 이번 읽기에서 로컬 저장소와 일치했습니다. 원격 최신성은 확인하지 않았습니다.",
        ),
        (_, C::Changed) => text(
            locale,
            "The observed snapshot differs from the explanation’s original snapshot. The comparison includes files, directory boundaries and Git metadata. Code change and semantic impact are undetermined.",
            "관찰한 스냅샷이 설명의 작성 당시 스냅샷과 다릅니다. 파일·디렉터리 범위와 Git 정보가 비교에 포함됩니다. 코드 변경 여부와 설명에 미친 영향은 확인이 필요합니다.",
        ),
        (_, C::Unavailable) => text(
            locale,
            "Repository comparison: unavailable. The retained explanation describes its original basis; current correspondence is unknown.",
            "저장소 비교: 이용 불가. 보존된 설명은 작성 당시 근거를 설명하며 현재 대응은 알 수 없습니다.",
        ),
        (_, C::NotChecked) => text(
            locale,
            "No current repository comparison is established for this publication.",
            "이 설명에는 현재 저장소 비교가 확립되지 않았습니다.",
        ),
    }
}

pub(super) fn repository_comparison_label(
    locale: ViewerLocale,
    state: volicord_projections::RepositoryComparisonState,
) -> &'static str {
    use volicord_projections::RepositoryComparisonState as C;
    match state {
        C::VerifiedAtRead => text(locale, "Repository matched", "저장소 일치"),
        C::Changed => text(locale, "Snapshot differs", "스냅샷 다름"),
        C::Unavailable => text(locale, "Comparison unavailable", "저장소 비교 불가"),
        C::NotChecked => text(locale, "Repository not compared", "저장소 미비교"),
    }
}

pub(super) fn repository_comparison_icon() -> &'static str {
    "<svg class=\"comparison-icon\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M8 5V3H3v13h3M8 7h13v14H8z\"/><path data-comparison-icon=\"verified_at_read\" d=\"m11 14 2 2 5-5\"/><path data-comparison-icon=\"changed\" d=\"m12 11 5 5m0-5-5 5\"/><path data-comparison-icon=\"unavailable\" d=\"M14.5 10v5m0 2v1\"/><path data-comparison-icon=\"not_checked\" d=\"M11 14h7\"/></svg>"
}

fn publication_state_label(
    locale: ViewerLocale,
    state: volicord_projections::ExplanationState,
) -> &'static str {
    use volicord_projections::ExplanationState as E;
    match state {
        E::Current => text(locale, "Available", "읽을 수 있음"),
        E::Stale => text(locale, "Basis changed", "근거 변경됨"),
        E::Missing => text(locale, "Not recorded", "기록 없음"),
        E::Deleted => text(locale, "Deleted", "삭제됨"),
        E::Withheld => text(locale, "Withheld", "보류됨"),
        E::Unavailable => text(locale, "Unavailable", "이용 불가"),
        E::Unsupported => text(locale, "Unsupported format", "지원하지 않는 형식"),
        E::Corrupt => text(locale, "Integrity unavailable", "무결성 확인 불가"),
    }
}

fn render_applicability(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    snapshot: bool,
    comparison_disclosure: bool,
) {
    let basis = &answers.applicability;
    use volicord_projections::ExplanationState as E;
    if let Some(head) = answers
        .provenance
        .as_ref()
        .and_then(|p| p.evidence.iter().find(|e| e.key == "repository_basis"))
        .and_then(|e| e.content["repository"]["observation_basis"]["git"]["head"].as_str())
    {
        html.push_str(&format!("<p class=\"explained-code-basis\">{} <code>{}</code>. {}</p>",text(r.locale,"Recorded local code basis · Git HEAD:","기록된 로컬 코드 기준 · Git HEAD:"),escape(head),text(r.locale,"Read the described local changes in context; a repository match does not establish public-release availability.","본문에 설명된 로컬 변경 범위를 함께 확인하세요. 저장소 일치는 공개 배포 여부를 뜻하지 않습니다.")));
    }
    let article_state = publication_state_label(r.locale, answers.explanation_state);
    html.push_str(&format!("<div class=\"reading-metadata\"{}><div class=\"publication-status-row\"><p class=\"publication-status\" data-publication-state=\"{:?}\"><span class=\"record-status-label sr-only\">{}</span><span class=\"publication-state-badge\"><svg class=\"publication-icon\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M6 3h8l4 4v14H6zM14 3v5h4\"/><path d=\"{}\"/></svg><span>{article_state}</span></span></p>",publication_scope(answers),answers.explanation_state,text(r.locale,"Explanation state","설명 상태"),if answers.explanation_state==E::Current {"m8 14 2 2 5-5"} else {"M8 12h7m-7 4h5"}));
    let label = repository_comparison_label(r.locale, basis.repository_comparison);
    let (comparison_tag, badge_tag) = if comparison_disclosure {
        ("details", "summary")
    } else {
        ("div", "p")
    };
    html.push_str(&format!(
        "<{comparison_tag} class=\"applicability\"{} data-comparison-state=\"{}\"><{badge_tag} class=\"comparison-status\">{}<span data-comparison-label>{label}</span></{badge_tag}>",
        publication_scope(answers),
        serde_json::to_value(basis.repository_comparison)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
        repository_comparison_icon()
    ));
    if !comparison_disclosure {
        html.push_str("</div></div>");
    }
    html.push_str(&format!(
        "<div class=\"comparison-caveats\"><p class=\"comparison-detail\">{}</p>",
        comparison_label(r.locale, snapshot, basis.repository_comparison)
    ));
    if !basis.explained_snapshots.is_empty() {
        html.push_str("<dl>");
    }
    let mut displayed_snapshots = std::collections::BTreeSet::new();
    for source in &basis.explained_snapshots {
        if !displayed_snapshots
            .insert((&source.repository_snapshot_id, &source.analysis_snapshot_id))
        {
            continue;
        }
        html.push_str(&format!(
            "<dt>{}</dt><dd><code>{}</code></dd><dt>Analysis</dt><dd><code>{}</code></dd>",
            text(
                r.locale,
                "Explained repository snapshot",
                "설명한 저장소 스냅샷"
            ),
            escape(&source.repository_snapshot_id),
            escape(&source.analysis_snapshot_id)
        ));
    }
    if !basis.explained_snapshots.is_empty() {
        html.push_str("</dl>");
    }
    html.push_str("</div>");
    if comparison_disclosure {
        html.push_str("</details></div>");
    }
    html.push_str("<div class=\"work-dates reading-dates\">");
    for (index, (label, value)) in [
        (
            text(r.locale, "Explanation recorded at", "설명 기록 시각"),
            basis.generated_at_unix_micros,
        ),
        (
            text(
                r.locale,
                if snapshot {
                    "Export comparison basis"
                } else {
                    "Checked at"
                },
                if snapshot {
                    "내보내기 비교 근거 시각"
                } else {
                    "확인 시각"
                },
            ),
            basis.checked_at_unix_micros,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        html.push_str(&format!(
            "<span class=\"work-date\"><span>{label}</span><span{}>{}</span></span>",
            if index == 1 {
                " data-comparison-time"
            } else {
                ""
            },
            value.and_then(|value| observation_time(TimestampMicros::from_unix_micros(value)).map(|(instant, calendar)| format!("<time datetime=\"{instant}\" data-recorded-at=\"{value}\">{calendar}</time>")))
                .unwrap_or_else(|| text(r.locale, "Date unavailable", "날짜 확인 불가").into())
        ));
    }
    html.push_str("</div></div>");
    if matches!(
        answers
            .provenance
            .as_ref()
            .map(|provenance| provenance.subject),
        Some(volicord_projections::ExplanationSubject::Repository(_))
    ) {
        html.push_str(&format!("<p class=\"source-note comparison-basis-note\">{}</p>", text(r.locale,
            "The article describes the code inspected for this publication. The status above shows the latest available comparison with the local repository.",
            "본문은 설명을 작성할 때 살펴본 코드를 다룹니다. 위 상태는 로컬 저장소와의 최신 비교 결과를 보여줍니다.")));
    }
}

fn explanation_diagnostic(html: &mut String, r: &ViewerRequest, answers: &ReaderAnswers<'_>) {
    if let Some(diagnostic) = &answers.diagnostic {
        // Diagnostics remain exact in detail. The ordinary notice names only a
        // reason explicitly supplied by the dependency, never infers a cause.
        let reason = limitation_label(r.locale, answers.applicability.limitation);
        html.push_str(&format!(
            "<div class=\"reading-warning explanation-diagnostic\" role=\"note\" data-warning=\"source\" data-severity=\"caution\"><p class=\"dependency-reason\"><strong>{}:</strong> {}</p><details><summary>{}</summary><p>{}</p></details></div>",
            text(r.locale, "Explanation limitation", "설명 한계"), reason,
            text(r.locale, "Exact dependency diagnostic", "정확한 의존 근거 진단"), escape(diagnostic)
        ));
    }
}

fn source_excerpt_anchor(
    answers: &ReaderAnswers<'_>,
    c: &volicord_projections::ExplanationCitation,
) -> String {
    // Match same_source_range: equal bytes alone never identify a Source.
    let mut binding = c.clone();
    binding.claim_start_byte = 0;
    binding.claim_end_byte = 0;
    binding.claim_sha256.clear();
    let key = serde_json::to_string(&binding).unwrap_or_default();
    format!(
        "reader-{}-source-{}",
        answers.namespace,
        volicord_projections::explanation_text_hash(&key).trim_start_matches("sha256:")
    )
}

fn citation_use_label(
    locale: ViewerLocale,
    use_kind: volicord_projections::ExplanationSourceUse,
) -> &'static str {
    match use_kind {
        volicord_projections::ExplanationSourceUse::CurrentCode => text(
            locale,
            "Observed file in selected snapshot",
            "선택 스냅샷에서 관측한 파일",
        ),
        volicord_projections::ExplanationSourceUse::BeforeCode => {
            text(locale, "Before: historical observation", "이전: 과거 관측")
        }
        volicord_projections::ExplanationSourceUse::ObservedExecution => {
            text(locale, "Observed command output", "관측된 명령 출력")
        }
    }
}

fn render_source_excerpts(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    snapshot: bool,
) {
    let Some(provenance) = &answers.provenance else {
        return;
    };
    if provenance.citations.is_empty() {
        return;
    }
    let pane = format!("reader-{}-evidence", answers.namespace);
    html.push_str(&format!("<aside class=\"appendix\" id=\"{pane}\" role=\"region\" aria-label=\"{}\" data-reading-role=\"cited-source\" data-statement-role=\"observed-fact\">", text(r.locale,"Evidence","근거")));
    let mut seen = std::collections::BTreeMap::new();
    let mut payloads = String::new();
    let mut metadata_blocks = String::new();
    let mut selected_styles = String::new();
    diagram_source_contexts(html, &mut selected_styles, r, answers);
    for (index, answer) in answers.prose.iter().enumerate() {
        for (n, c) in answer.citations.iter().enumerate() {
            let anchor = source_point_anchor(answers, index, n);
            let excerpt = answers
                .source_excerpts
                .iter()
                .find(|e| e.citation.same_source_range(c));
            let claim = answer
                .text
                .get(c.claim_start_byte..c.claim_end_byte)
                .unwrap_or("");
            let selected_claim = if matches!(
                answer.role,
                volicord_projections::AnswerRole::GeneratedInterpretation
            ) {
                crate::authored_text::selected(
                    &answer.text,
                    c.claim_start_byte,
                    c.claim_end_byte,
                    r.locale == ViewerLocale::Korean,
                )
            } else {
                escape(claim)
            };
            let selected_question = evidence_question(r, answers);
            let range = source_excerpt_anchor(answers, c);
            let next_key = seen.len();
            let first_payload = !seen.contains_key(&range);
            let code_key = *seen.entry(range.clone()).or_insert(next_key);
            let point_key = format!("{index}-{n}");
            html.push_str(&format!("<section class=\"source-point\" id=\"{}\" data-point-key=\"{point_key}\" data-code-key=\"{code_key}\" data-origin=\"{}\" data-source-id=\"{}\" data-range-sha256=\"{}\" data-citation-binding=\"{}\" data-cited-code=\"{range}\" data-source-metadata=\"{anchor}-observation-data\" data-unit-index=\"{index}\" data-citation-index=\"{n}\" tabindex=\"-1\"{}><div class=\"point-bar reading-panel-header\"><strong>{}</strong><a class=\"return panel-close\" href=\"#{}\" aria-label=\"{}\">×</a><span class=\"point-counter\">{} · {} {}/{}</span></div><p class=\"point-title\">{}</p><p class=\"evidence-context-label\">{}</p><div class=\"evidence-claim\" lang=\"{}\">{}</div><p class=\"evidence-selection-context\" hidden></p>",anchor,reader_claim_anchor(answers,index),escape(&c.source_id),escape(&c.range_sha256),escape(&serde_json::to_string(c).unwrap_or_default()),publication_scope(answers),text(r.locale,"Evidence","근거"),reader_claim_anchor(answers,index),text(r.locale,"Return to explanation","설명으로 돌아가기"),answer_title(&answer.question,r.locale),text(r.locale,"Source","근거"),n+1,answer.citations.len(),selected_question,text(r.locale,"Selected explanation","선택한 설명"),escape(&content_language_tag(&provenance.language)),selected_claim));
            if selected_claim != escape(claim) {
                html.push_str(&format!(
                    "<template class=\"claim-format\">{selected_claim}</template>"
                ));
            }
            diagram_source_origins(html, answers, index, n);
            let mut context = String::new();
            if !answer.citations.is_empty() {
                html.push_str(&format!("<details class=\"range-selector\"><summary>{} · {}</summary><nav class=\"point-others\">",text(r.locale,"Choose evidence range","근거 범위 선택"),answer.citations.len()));
                for (other, other_c) in answer.citations.iter().enumerate() {
                    html.push_str(&format!(
                        "<a href=\"#{}\"{}>{} {} · {}:{}–{}</a>",
                        source_point_anchor(answers, index, other),
                        if other == n {
                            " aria-current=\"true\""
                        } else {
                            ""
                        },
                        text(r.locale, "Source", "근거"),
                        other + 1,
                        escape(&other_c.locator),
                        other_c.start_line,
                        other_c.end_line
                    ));
                }
                html.push_str("</nav></details>");
            }
            html.push_str(&format!(
                "<h3 class=\"source-path\">{}:{}–{}</h3>",
                escape(&c.locator),
                c.start_line,
                c.end_line
            ));
            if c.use_kind == volicord_projections::ExplanationSourceUse::ObservedExecution {
                let observed = excerpt
                    .map(|e| {
                        timestamp_label(
                            TimestampMicros::from_unix_micros(e.observed_at_unix_micros),
                            r.locale,
                        )
                    })
                    .unwrap_or_else(|| text(r.locale, "Date unavailable", "날짜 확인 불가").into());
                html.push_str(&format!("<p class=\"source-note source-stream\">{} · {} {}–{} · bytes {}–{} · {}: {}</p>",
                    escape(&c.field),text(r.locale,"Command output lines","명령 출력 행"),c.start_line,c.end_line,c.start_byte,c.end_byte,
                    text(r.locale,"Source observed at","근거 관측 시각"),escape(&observed)));
            }
            html.push_str(&format!(
                "<p class=\"evidence-correspondence\" data-evidence-comparison>{}</p>",
                comparison_label(
                    r.locale,
                    snapshot,
                    answers.applicability.repository_comparison
                )
            ));
            if !snapshot {
                if let Some(deadline) = answers
                    .applicability
                    .source_ranges
                    .iter()
                    .find(|a| a.unit_index == index && a.citation_index == n && a.available)
                    .and_then(|a| a.expires_at_unix_micros)
                {
                    html.push_str(&format!("<span class=\"source-deadline\" hidden data-expires-at=\"{deadline}\"></span>"));
                }
            }
            html.push_str(&format!("<div data-statement-role=\"generated-interpretation\" data-question=\"{}\" data-paragraph=\"{}\" data-claim-start=\"{}\" data-claim-end=\"{}\"></div>",escape(&answer.question),index+1,c.claim_start_byte,c.claim_end_byte));

            context.push_str(&format!(
                "<p class=\"source-note\">{}</p>",
                citation_use_label(r.locale, c.use_kind)
            ));
            html.push_str(&format!("<span class=\"claim-quote\" hidden>{}</span><details class=\"evidence-original evidence-connected-context evidence-disclosure\"><summary>{}</summary><blockquote lang=\"{}\">{}</blockquote></details>",escape(claim),text(r.locale,"Connected body passage","연결된 본문 문장"),escape(&content_language_tag(&provenance.language)),selected_claim));
            if excerpt.is_none() {
                if let Some(status) = answers
                    .applicability
                    .source_ranges
                    .iter()
                    .find(|a| a.citation.same_source_range(c) && !a.available)
                {
                    html.push_str(&format!(
                        "<p class=\"source-note range-unavailable\" data-range-state=\"{}\">{}</p>",
                        escape(
                            serde_json::to_value(status.limitation)
                                .unwrap_or_default()
                                .as_str()
                                .unwrap_or("unavailable")
                        ),
                        range_limitation_label(r.locale, status.limitation)
                    ));
                } else {
                    html.push_str(&format!(
                        "<p class=\"source-note initial-range-omission\">{}</p>",
                        text(
                            r.locale,
                            "This cited range was omitted by the shared code-reading bound.",
                            "이 인용 범위는 공통 코드 읽기 한도로 생략되었습니다."
                        )
                    ));
                }
            }
            html.push_str("</section>");
            let mut metadata = String::new();
            {
                let html = &mut metadata;
                if let Some(e) = excerpt {
                    if c.use_kind == volicord_projections::ExplanationSourceUse::CurrentCode {
                        let comparison=match e.comparison.as_deref() {
                        Some("changed")=>text(r.locale,"The explicit before/after file observations differ. Selected ranges are not a diff.","명시적 이전/이후 파일 관측이 다릅니다. 선택된 범위는 diff가 아닙니다."),
                        Some("no_change")=>text(r.locale,"The paired file observations have identical bytes. No change is shown.","짝지어진 파일 관측의 바이트가 동일합니다. 변경이 표시되지 않습니다."),
                        _=>text(r.locale,"Before-state was not retained. A before/after comparison is unavailable.","이전 상태가 보존되지 않았습니다. 이전/이후 비교를 이용할 수 없습니다."),
                    };
                        context.push_str(&format!("<p class=\"source-note\">{}</p>", comparison));
                        if let Some(before_index) = e.before_source_id.as_ref().and_then(|id| {
                            answer.citations.iter().position(|b| {
                                &b.source_id == id
                                    && b.use_kind
                                        == volicord_projections::ExplanationSourceUse::BeforeCode
                            })
                        }) {
                            context.push_str(&format!(
                                "<p><a href=\"#{}\">{}</a></p>",
                                source_point_anchor(answers, index, before_index),
                                text(
                                    r.locale,
                                    "Read the retained before observation",
                                    "보존된 이전 관측 읽기"
                                )
                            ));
                        }
                    }
                    if e.source_representation.as_deref() == Some("bounded_excerpt") {
                        context.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,"Bounded file observation: surrounding code was not retained. Coordinates refer to the repository file; missing context remains unobserved.","제한된 파일 관측: 주변 코드는 보존되지 않았습니다. 좌표는 저장소 파일 기준이며 누락된 맥락은 관측되지 않았습니다.")));
                    }
                    if first_payload {
                        selected_styles.push_str(&format!("#{pane}:has(>.cited-code[data-code-key=\"{code_key}\"]:target,>.cited-code[data-code-key=\"{code_key}\"] :target)>[data-point-key=\"{point_key}\"]{{display:block}}"));
                        payloads.push_str(&format!("<details class=\"cited-code evidence-disclosure\" id=\"{range}\" data-code-key=\"{code_key}\" data-source-id=\"{}\" data-range-sha256=\"{}\" data-default-point=\"{anchor}\" open{}><summary>{}</summary>",escape(&c.source_id),escape(&c.range_sha256),publication_scope(answers),text(r.locale,"Complete cited code","인용된 전체 코드")));
                        if let Some(origin) = &e.code_origin {
                            payloads.push_str(&format!("<p class=\"source-note code-origin\">{}: {}:{}–{} · {} {} · {} · {} {}–{}</p>",
                                text(r.locale,"Verified code origin","검증된 코드 원본"),escape(&origin.path),origin.start_line,origin.end_line,
                                text(r.locale,"revision","리비전"),escape(&origin.revision),
                                text(r.locale,"Byte equality only; command coordinates and observation time remain separate. No current-code correspondence or experiment rerun is established.","바이트 일치만 확인했습니다. 명령 출력 좌표와 관측 시각은 별개이며, 현재 코드 대응이나 실험 재실행을 뜻하지 않습니다."),
                                text(r.locale,"Original file bytes","원본 파일 바이트"),origin.start_byte,origin.end_byte));
                        }
                        let syntax =
                            crate::source_highlight::origin_language(e.code_origin.as_ref())
                                .or_else(|| {
                                    crate::source_highlight::language(
                                        c,
                                        e.source_representation.as_deref(),
                                        e.execution.is_some(),
                                    )
                                });
                        if e.text.contains('\0') {
                            payloads.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,"This excerpt contains NUL characters. HTML parsing displays replacement characters for NUL; exact NUL text is available only in the permitted live citation response.","이 발췌에는 NUL 문자가 있습니다. HTML 파서는 NUL을 대체 문자로 표시합니다. 정확한 NUL 텍스트는 허용된 실시간 인용 응답에서만 읽을 수 있습니다.")));
                        }
                        payloads.push_str(&format!(
                            "<p class=\"code-caption\">{} · {}</p>",
                            syntax.map(|s| s.label()).unwrap_or(text(
                                r.locale,
                                "Plain text",
                                "일반 텍스트"
                            )),
                            text(
                                r.locale,
                                "Observed cited range · syntax colors are a reading aid",
                                "관측된 인용 범위 · 구문 색상은 읽기 보조 표시"
                            )
                        ));
                        payloads.push_str(&format!("<pre class=\"code-region\" tabindex=\"0\" role=\"region\" aria-label=\"{}: {}:{}–{}\"><span class=\"source-line-numbers\" aria-hidden=\"true\">{}</span><code lang=\"\" data-syntax=\"{}\">{}</code></pre>",text(r.locale,"Original Source","Source 원문"),escape(&c.locator),c.start_line,e.displayed_end_line,e.text.split_inclusive('\n').enumerate().map(|(line,_)|format!("<span data-line=\"{}\"></span>",c.start_line+line)).collect::<String>(),syntax.map(|s|s.key()).unwrap_or("plain"),crate::source_highlight::html(&e.text,syntax)));
                    }
                    if first_payload && e.omitted_utf8_bytes > 0 {
                        payloads.push_str(&format!(
                        "<p class=\"source-note initial-range-omission\">{}: {} · {}–{} · bytes {}–{}</p>",
                        text(
                            r.locale,
                            "Omitted UTF-8 bytes in this cited range",
                            "이 인용 범위에서 생략된 UTF-8 바이트"
                        ),
                        e.omitted_utf8_bytes,
                        c.start_line,
                        e.displayed_end_line,
                        c.start_byte,
                        e.displayed_end_byte
                    ));
                    }
                    if first_payload {
                        payloads.push_str("</details>");
                    }
                    if let Some(execution) = &e.execution {
                        html.push_str(&format!(
                            "<p class=\"source-note\">{}: {} · {}: {}</p>",
                            text(r.locale, "Observed exit", "관측 종료 코드"),
                            escape(&execution["exit_code"].to_string()),
                            text(r.locale, "Termination", "종료 상태"),
                            escape(&execution["termination"].to_string())
                        ));
                    }
                }
                context.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,
                "This is the author's cited claim span. Range binding does not verify that each statement follows from this code.",
                "이것은 작성자가 인용한 주장 범위입니다. 범위 연결만으로 각 문장이 이 코드에서 성립하는지 검증되지는 않습니다.")));
                if !snapshot {
                    let endpoint = format!(
                    "/citation?project={}&subject={}&language={}&publication={}&realization={}&unit={}&citation={}&offset=0",
                    r.project_id,
                    percent_encode(&provenance.subject.key()),
                    percent_encode(&provenance.language),
                    percent_encode(provenance.publication_id.as_deref().unwrap_or("")),
                    percent_encode(&provenance.realization_fingerprint),
                    index,
                    n
                );
                    html.push_str(&format!("<div class=\"citation-inspection\" data-citation-url=\"{}\" data-publication-id=\"{}\" data-realization=\"{}\" data-unit=\"{}\" data-citation=\"{}\"><p class=\"source-note citation-status\" role=\"status\"></p><button type=\"button\" class=\"citation-read\">{}</button></div>",
                    escape(&endpoint),escape(provenance.publication_id.as_deref().unwrap_or("")),escape(&provenance.realization_fingerprint),index,n,
                    text(r.locale,"Read permitted cited bytes (up to 4,096)","허용된 인용 바이트 읽기 (최대 4,096)")));
                } else {
                    html.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,
                    "Offline: only the displayed bytes are included. Additional omitted evidence cannot be retrieved from this document.",
                    "오프라인: 표시된 바이트만 포함됩니다. 이 문서에서는 추가 생략 근거를 가져올 수 없습니다.")));
                }

                html.push_str(&format!("<details class=\"source-context\"><summary>{}</summary>{context}<p class=\"source-note\">{}: {} / {} UTF-8 bytes · {}</p></details>",
                text(r.locale,"Observation scope and limits", "관측 범위와 한계"),text(r.locale,"Included unique cited text", "포함된 고유 인용 텍스트"),
                answers.source_excerpts.iter().map(|e|e.text.len()).sum::<usize>(),volicord_projections::EXPLANATION_SOURCE_EXCERPT_BYTE_LIMIT,if snapshot {text(r.locale,"Offline: embedded windows only", "오프라인: 포함된 범위만 제공")} else {text(r.locale,"Live citation pages: up to 4,096 bytes", "실시간 인용 페이지: 최대 4,096바이트")}));
                diagram_source_returns(html, r, answers, index, n);
                let observed = excerpt
                    .map(|e| {
                        timestamp_label(
                            TimestampMicros::from_unix_micros(e.observed_at_unix_micros),
                            r.locale,
                        )
                    })
                    .unwrap_or_else(|| text(r.locale, "Date unavailable", "날짜 확인 불가").into());
                html.push_str(&format!("<details><summary>{}</summary><p>{}: {}</p><pre>{}</pre></details>",text(r.locale,"Source identity · observed scope","Source identity · 관측 범위"),text(r.locale,"Source observed at","근거 관측 시각"),escape(&observed),escape(&format!("output: {}\nsubject: {:?}\ncitation: {c:#?}\nCanonical Work revision: {:?}\nobserved at (Unix microseconds): {:?}",provenance.realization_fingerprint,provenance.subject,excerpt.map(|e|e.work_revision),excerpt.map(|e|e.observed_at_unix_micros)))));
            }
            metadata_blocks.push_str(&format!("<details class=\"source-metadata evidence-disclosure\" id=\"{anchor}-observation-data\" data-point-key=\"{point_key}\" data-source-context=\"{anchor}\" data-source-id=\"{}\"{}><summary>{}</summary>{metadata}</details>",escape(&c.source_id),publication_scope(answers),text(r.locale,"Observation information and limits","관측 정보와 한계")));
            selected_styles.push_str(&format!("#{pane}:has(>[data-point-key=\"{point_key}\"]:target,>[data-point-key=\"{point_key}\"] :target)>:is(.cited-code[data-code-key=\"{code_key}\"],[data-point-key=\"{point_key}\"]){{display:block}}"));
        }
    }
    if answers.omitted_source_excerpt_count > 0 {
        empty_state(
            html,
            &format!(
                "{}: {}",
                text(r.locale, "Omitted cited excerpts", "생략된 인용 발췌"),
                answers.omitted_source_excerpt_count
            ),
        );
    }
    html.push_str(&payloads);
    html.push_str(&metadata_blocks);
    html.push_str(&format!("<style>{selected_styles}</style></aside>"));
}
fn render_response_origin(
    html: &mut String,
    r: &ViewerRequest,
    origin: volicord_context::CurrentHostResponseOrigin,
) {
    if origin == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator {
        html.push_str(&format!(
            "<p class=\"source-note\" data-response-origin=\"{}\">{}</p>",
            origin.as_str(),
            volicord_projections::delegated_test_response_label(r.locale.fixed())
        ));
    }
}

fn render_opening_rationale(html: &mut String, r: &ViewerRequest, rationale: Option<&str>) {
    html.push_str(&format!(
        "<p class=\"related-rationale-label\"><strong>{}</strong></p>",
        text(r.locale, "Recorded response rationale", "기록된 응답 근거")
    ));
    if let Some(rationale) = rationale {
        html.push_str(&format!(
            "<blockquote lang=\"\">{}</blockquote>",
            escape(rationale)
        ));
    } else {
        html.push_str(&format!(
            "<p class=\"source-note\">{}</p>",
            text(
                r.locale,
                "No rationale was recorded.",
                "기록된 근거가 없습니다."
            )
        ));
    }
}

fn related_decisions_and_learning_label(locale: ViewerLocale) -> &'static str {
    text(
        locale,
        "Related Decisions and Learning",
        "관련 결정 및 학습",
    )
}

fn work_detail(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    w: &UnderstandingWork,
    snapshot: bool,
) {
    html.push_str(&format!(
        "<section class=\"snapshot-page\" id=\"work-{}\">",
        w.work_item_id
    ));
    let answers = volicord_projections::work_answers(w, &r.requested_language, r.locale.fixed());
    let mut records = String::new();
    contextual_limits(&mut records, r, p, snapshot);
    let mut seen_decisions = std::collections::BTreeSet::new();
    let decisions = p
        .selected_work_decisions
        .iter()
        .chain(p.decision_catalog.iter().filter(|_| snapshot))
        .filter(|d| w.decision_ids.contains(&d.decision.decision_id))
        .filter(|d| seen_decisions.insert(d.decision.decision_id))
        .collect::<Vec<_>>();
    if decisions.len() < w.decision_ids.len() {
        empty_state(&mut records,text(r.locale,
            "Some related Decision records are outside this publication's bounded selection. Use the exact Work in the live reader or CLI/MCP to inspect them.",
            "일부 관련 Decision은 이 문서의 제한된 선택 범위 밖에 있습니다. live 독자 또는 CLI/MCP에서 정확한 Work로 확인하세요."));
    }
    let learning = related_learning(p, w.work_item_id);
    let delegated = volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator;
    let work_has_delegated_response = decisions
        .iter()
        .any(|d| d.decision.response_origin == delegated)
        || learning
            .iter()
            .any(|(c, _)| c.latest_learning_response_origin == delegated);
    let mut related = String::new();
    let mut decision_sources = String::new();
    for d in decisions {
        decision_detail(
            &mut related,
            &mut decision_sources,
            r,
            d,
            p,
            w.work_item_id,
            snapshot,
        );
    }
    for (candidate, basis) in learning {
        learning_card(&mut related, r, w.work_item_id, candidate, basis);
    }
    for q in p
        .resume
        .open_questions
        .iter()
        .filter(|q| w.open_question_ids.contains(&q.question_id))
    {
        records.push_str(&format!("<p>{}</p>", escape(&q.prompt)));
    }
    render_document(
        html,
        r,
        &answers,
        Some(w),
        None,
        DocumentAttachments {
            records: &records,
            related: &related,
            work_has_delegated_response,
        },
        snapshot,
    );
    html.push_str(&decision_sources);
    html.push_str("</section>");
}

fn render_recorded_choice(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    d: &volicord_projections::UnderstandingDecision,
) {
    html.push_str(&format!("<section class=\"reading-section recorded-choice\" id=\"{}\" tabindex=\"-1\" data-statement-role=\"verified-canonical\">", document_anchor(answers,"choice")));
    heading(
        html,
        2,
        text(
            r.locale,
            "Recorded choice and reasons",
            "기록된 선택과 이유",
        ),
    );
    if let Some(question) = &d.decision.question_context {
        heading(html, 3, text(r.locale, "The question", "질문"));
        html.push_str(&format!(
            "<blockquote lang=\"\">{}</blockquote>",
            escape(&question.prompt)
        ));
    }
    heading(
        html,
        3,
        text(
            r.locale,
            "Alternatives · expected consequences",
            "대안 · 예상 결과",
        ),
    );
    html.push_str("<dl class=\"choice-alternatives\">");
    for alternative in &d.decision.displayed_alternatives {
        definition(html, &alternative.label, &alternative.consequence);
    }
    html.push_str("</dl>");
    heading(
        html,
        3,
        text(
            r.locale,
            "Recorded agent recommendation",
            "기록된 에이전트 권고",
        ),
    );
    if let Some(fact) =
        volicord_projections::decision_answers(&d.decision, &r.requested_language, r.locale.fixed())
            .facts
            .iter()
            .find(|f| f.question == "RecommendedChoice")
    {
        html.push_str(&format!("<p>{}</p>", escape(&fact.text)));
    }
    if let Some(reason) = &d.reading.recommendation_rationale.original_text {
        html.push_str(&format!(
            "<blockquote lang=\"\">{}</blockquote>",
            escape(reason)
        ));
    }
    heading(html, 3, text(r.locale, "Recorded choice", "기록된 선택"));
    html.push_str(&format!(
        "<p>{}</p>",
        escape(&decision_choice_attribution(&d.decision, r.locale))
    ));
    if let Some(reason) = &d.reading.user_rationale.original_text {
        heading(
            html,
            3,
            text(
                r.locale,
                "Recorded response rationale · quotation",
                "기록된 응답 근거 · 인용",
            ),
        );
        html.push_str(&format!(
            "<blockquote lang=\"\">{}</blockquote>",
            escape(reason)
        ));
    } else {
        html.push_str(&format!(
            "<p class=\"source-note\">{}</p>",
            text(
                r.locale,
                "User rationale is not recorded; agent recommendation does not supply it.",
                "사용자 근거가 기록되지 않았습니다. 에이전트 권고는 이를 대신하지 않습니다."
            )
        ));
    }
    html.push_str(&format!("<p class=\"scope-summary\">{}</p><p class=\"source-note\">{}</p></section>",
        escape(decision_scope_label(d.decision.work_scope, r.locale)),
        text(r.locale, "These are retained statements and expected consequences, not verified implementation effects. Source availability is assessed separately.",
            "보존된 진술과 예상 결과이며 검증된 구현 효과가 아닙니다. Source 가용성은 별도로 확인합니다.")));
}

pub(super) fn decision_answers(
    r: &ViewerRequest,
    decision: &BriefDecision,
) -> volicord_projections::QuestionAnswers {
    let mut answers =
        volicord_projections::decision_answers(decision, &r.requested_language, r.locale.fixed());
    if matches!(decision.work_scope, DecisionWorkScope::WorkItem(_)) {
        if let Some(scope) = answers
            .facts
            .iter_mut()
            .find(|a| a.question == "DeclaredScope")
        {
            scope.text = text(
                r.locale,
                "Declared Work scope: the linked Work; inspect evidence for its identity.",
                "선언된 작업 범위: 연결된 작업. 식별자는 근거에서 확인하세요.",
            )
            .into();
        }
    }
    answers
}
fn decision_detail(
    html: &mut String,
    sources: &mut String,
    r: &ViewerRequest,
    d: &volicord_projections::UnderstandingDecision,
    p: &ProjectProjection,
    work: ContextItemId,
    snapshot: bool,
) {
    html.push_str(&format!("<section id=\"work-{work}-decision-{}\" class=\"decision-reading\" tabindex=\"-1\" data-decision-id=\"{}\" data-decision-scope=\"{}\">", d.decision.decision_id, d.decision.decision_id, decision_scope_key(d.decision.work_scope)));
    let answers = decision_answers(r, &d.decision);
    let mut records = String::new();
    contextual_limits(&mut records, r, p, snapshot);
    heading(
        &mut records,
        3,
        text(
            r.locale,
            "Alternatives and expected trade-offs",
            "대안과 예상 절충",
        ),
    );
    records.push_str("<ul class=\"alternatives\">");
    for alternative in &d.decision.displayed_alternatives {
        list_item(
            &mut records,
            &format!("{}: {}", alternative.label, alternative.consequence),
        );
    }
    records.push_str("</ul>");
    heading(
        &mut records,
        3,
        text(r.locale, "Declared applicability", "선언된 적용 범위"),
    );
    records.push_str("<dl>");
    definition(
        &mut records,
        text(r.locale, "Typed scope", "명시적 범위"),
        decision_scope_label(d.decision.work_scope, r.locale),
    );
    definition(
        &mut records,
        text(r.locale, "Declared paths", "선언된 경로"),
        &d.declared_paths.join(", "),
    );
    definition(
        &mut records,
        text(r.locale, "Original response rationale", "원래 응답 근거"),
        d.reading
            .user_rationale
            .original_text
            .as_deref()
            .unwrap_or(""),
    );
    definition(
        &mut records,
        text(
            r.locale,
            "Original recommendation rationale",
            "원래 권고 이유",
        ),
        d.reading
            .recommendation_rationale
            .original_text
            .as_deref()
            .unwrap_or(""),
    );
    for (label, original) in [
        (
            text(r.locale, "Reading basis", "읽기 근거"),
            format!("{:?}", d.reading),
        ),
        (
            text(
                r.locale,
                "Decision and exact Question basis",
                "결정 및 정확한 질문 근거",
            ),
            format!("{:?}", d.decision),
        ),
    ] {
        records.push_str(&format!(
            "<div><dt>{}</dt><dd><details class=\"raw-disclosure\"><summary>{}</summary><pre>{}</pre></details></dd></div>",
            escape(label), text(r.locale, "Original record data", "원문 데이터"), escape(&original)
        ));
    }
    records.push_str("</dl>");
    for gap in d.known_link_gaps.iter().chain(&d.decision.known_limits) {
        empty_state(&mut records, gap);
    }
    // Related Decisions share their Work's outline but keep independent
    // publication/lifetime authority and exact claim/range origins.
    let reader = ReaderAnswers::new(
        &answers,
        r.project_id,
        &format!("work:{work}/decision:{}", d.decision.decision_id),
        &r.requested_language,
        "article",
    );
    let heading = reader
        .prose
        .iter()
        .enumerate()
        .find(|(_, a)| a.question == "Heading");
    let title = heading
        .map(|(_, unit)| unit.text.clone())
        .unwrap_or_else(|| decision_choice_attribution(&d.decision, r.locale));
    let heading_id = heading.map_or_else(
        || document_anchor(&reader, "summary"),
        |(index, _)| reader_claim_anchor(&reader, index),
    );
    let body_id = document_anchor(&reader, "reading");
    // The outline targets the hidden body, so native fragment navigation also
    // opens this exact Decision. Its summary retains the compact title/state.
    html.push_str(&format!("<details class=\"record-box related-decision\"><summary id=\"{heading_id}\"><h3 data-toc-entry data-toc-target=\"{body_id}\"><span class=\"related-card-title\" lang=\"{}\"{}>{}</span><span class=\"record-strip\"><span class=\"related-card-kind\">{}</span> {}</span></h3>",
        if heading.is_some() { escape(&content_language_tag(&r.requested_language)) } else { String::new() },
        publication_scope(&reader),escape(&title),text(r.locale,"Decision","결정"),brief_decision_state_label(d.decision.state,r.locale)));
    html.push_str(&format!(
        "</summary><div class=\"related-decision-body\" data-related-decision=\"{}\" id=\"{body_id}\" tabindex=\"-1\">",
        d.decision.decision_id
    ));
    if let Some(question) = &d.decision.question_context {
        html.push_str(&format!(
            "<blockquote class=\"decision-opening-question\" lang=\"\">{}</blockquote>",
            escape(&question.prompt)
        ));
    }
    html.push_str(
        "<div class=\"related-opening-response\" data-statement-role=\"verified-canonical\">",
    );
    html.push_str(&format!(
        "<p><strong>{}</strong> <span lang=\"\">{}</span></p>",
        text(r.locale, "Recorded choice", "기록된 선택"),
        escape(&decision_choice_attribution(&d.decision, r.locale))
    ));
    render_response_origin(html, r, d.decision.response_origin);
    render_opening_rationale(html, r, d.reading.user_rationale.original_text.as_deref());
    html.push_str("</div>");
    render_publication_metadata(html, r, &reader, snapshot, true);
    let mut synopsis = reader
        .prose
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.question == "Synopsis")
        .peekable();
    if let Some((index, _)) = heading {
        reader_inline_citations(html, r, &reader, index);
    }
    if synopsis.peek().is_some() {
        html.push_str(&format!(
            "<details class=\"decision-synopsis\"><summary>{}</summary>",
            text(r.locale, "Explanation synopsis", "설명 요약")
        ));
        for (index, _) in synopsis {
            reader_unit(html, r, &reader, index);
        }
        html.push_str("</details>");
    }
    opening_context(html, r, &reader, None, Some(d));
    explanation_diagnostic(html, r, &reader);
    document_evidence_availability(html, r, &reader);
    let mut content = String::new();
    for (index, _) in reader
        .prose
        .iter()
        .enumerate()
        .filter(|(_, a)| a.question == "ExplanationAvailability")
    {
        reader_unit(&mut content, r, &reader, index);
    }
    render_article_sections(
        &mut content,
        r,
        &reader,
        &reader.sections,
        false,
        snapshot,
        None,
    );
    // Nested reading preserves admitted units and indices, not another page.
    content = content
        .replace("<h3", "<h5")
        .replace("</h3>", "</h5>")
        .replace("<h2", "<h4")
        .replace("</h2>", "</h4>");
    html.push_str(&content);
    html.push_str(&format!("<details class=\"record-box decision-originals\"><summary>{}</summary><div id=\"{}\" tabindex=\"-1\">",text(r.locale,"Decision originals and evidence","결정 원문과 근거"),document_anchor(&reader,"audit")));
    let mut original_choice = String::new();
    render_recorded_choice(&mut original_choice, r, &reader, d);
    html.push_str(
        &original_choice
            .replace("<h3", "<h5")
            .replace("</h3>", "</h5>")
            .replace("<h2", "<h4")
            .replace("</h2>", "</h4>"),
    );
    render_evidence_index(html, r, &reader);
    html.push_str(&format!("<div class=\"record-facts\" data-record-subject=\"decision:{}\" data-statement-role=\"deterministic-derived\">",d.decision.decision_id));
    for fact in &reader.facts {
        html.push_str(&format!(
            "<p data-statement-role=\"deterministic-derived\">{}</p>",
            escape(&fact.text)
        ));
    }
    html.push_str("</div>");
    html.push_str(&records);
    if let Some(provenance) = &reader.provenance {
        html.push_str(&format!(
            "<details class=\"raw-disclosure\"{}><summary>{}</summary><pre>{}</pre></details>",
            publication_scope(&reader),
            text(
                r.locale,
                "Explanation publication provenance",
                "설명 발행 정보"
            ),
            escape(&format!("{provenance:?}"))
        ));
    }
    html.push_str("</div></details></div></details></section>");
    render_source_excerpts(sources, r, &reader, snapshot);
}

fn repository_explanation(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    snapshot: bool,
) {
    html.push_str("<section class=\"snapshot-page\" id=\"repository-explanation\" aria-label=\"Repository explanation\">");
    let answers = volicord_projections::explanation_answers(
        &p.repository_explanations,
        &r.requested_language,
        r.locale.fixed(),
    );
    render_answers(html, r, &answers, None, snapshot);
    html.push_str("</section>");
}

pub(super) fn surface(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
) {
    match &r.view {
        ViewerView::Overview => overview(html, r, p, u, false),
        ViewerView::Work { work: Some(_) } | ViewerView::WorkContext { .. } => {
            if let Some(w) = &p.selected_work {
                work_detail(html, r, p, w, false);
            }
        }
        ViewerView::Work { work: None }
        | ViewerView::WorkPage { .. }
        | ViewerView::WorkFilter { .. }
        | ViewerView::WorkQuery { .. } => {
            work_index(html, r, p, false);
        }
        ViewerView::RepositoryExplanation => repository_explanation(html, r, p, false),
    }
}
pub(super) fn snapshot(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
) {
    overview(html, r, p, u, true);
    work_index(html, r, p, true);
    let mut seen = std::collections::BTreeSet::new();
    for w in p
        .work_history
        .iter()
        .chain(p.selected_work.iter())
        .chain(&u.work_overview.current.items)
        .chain(&u.work_overview.completed.items)
        .chain(&u.work_overview.remaining.items)
        .chain(&u.work_overview.next_steps.items)
    {
        if seen.insert(w.work_item_id) {
            work_detail(html, r, p, w, true);
        }
    }
    repository_explanation(html, r, &p.for_repository_reading(), true);
}
fn work_index(html: &mut String, r: &ViewerRequest, p: &ProjectProjection, snapshot: bool) {
    if let Some(catalogue) = &p.work_catalogue {
        super::catalogue::index(html, r, p, catalogue);
        return;
    }
    html.push_str(
        "<section class=\"snapshot-page\" id=\"works\"><p class=\"eyebrow\">VOLICORD / WORK</p>",
    );
    html.push_str(&format!("<h1 class=\"index-title\">{}</h1><p class=\"intro index-intro\">{}</p><div class=\"work-list\">",text(r.locale,"Work","작업"),text(r.locale,"Read the work and its recorded progress.","작업의 내용과 진행 현황을 확인합니다.")));
    for w in &p.work_history {
        work_summary(html, r, w, snapshot);
    }
    if p.work_count == 0 {
        empty_state(
            html,
            text(
                r.locale,
                "No Work has been recorded.",
                "기록된 작업이 없습니다.",
            ),
        );
    }
    html.push_str("</div>");
    if !snapshot {
        pagination(
            html,
            r,
            r.view.detail().work_state.map_or(p.work_count, |s| {
                p.work_state_counts.get(&s).copied().unwrap_or(0)
            }),
            r.view.detail().work_page,
        );
    }
    html.push_str("</section>");
}

fn pagination(html: &mut String, r: &ViewerRequest, count: usize, page: usize) {
    html.push_str("<nav aria-label=\"List pages\">");
    for next in [
        page.checked_sub(1),
        page.checked_add(1)
            .filter(|next| next.saturating_mul(64) < count),
    ]
    .into_iter()
    .flatten()
    {
        link(
            html,
            r,
            r.view
                .detail()
                .work_state
                .map_or(ViewerView::WorkPage { page: next }, |state| {
                    ViewerView::WorkFilter { state, page: next }
                }),
            &format!("{} {}", text(r.locale, "Page", "페이지"), next + 1),
            None,
        );
    }
    html.push_str("</nav>");
}

fn related_learning(
    p: &ProjectProjection,
    work: ContextItemId,
) -> Vec<(
    &volicord_projections::CandidateInspection,
    &volicord_projections::LearningExplanationBasis,
)> {
    p.candidate_inspection
        .iter()
        .filter(|candidate| {
            candidate
                .learning_deliberation
                .as_ref()
                .is_some_and(|learning| learning.goal_context_id == work)
        })
        .filter_map(|candidate| Some((candidate, candidate.learning_explanation_basis.as_ref()?)))
        .collect()
}

fn learning_card(
    html: &mut String,
    r: &ViewerRequest,
    work: ContextItemId,
    candidate: &volicord_projections::CandidateInspection,
    basis: &volicord_projections::LearningExplanationBasis,
) {
    use volicord_projections::LearningSelectionOutcome as O;
    let state = match &basis.selection_outcome {
        O::Selected {
            completed: true, ..
        } => text(r.locale, "Selection complete", "선택 완료"),
        O::Selected {
            completed: false, ..
        } => text(
            r.locale,
            "Selected, awaiting completion",
            "선택됨 · 완료 대기",
        ),
        O::NotRecorded => text(r.locale, "Response not recorded", "응답 기록 없음"),
        O::Delegated => text(r.locale, "Selection delegated", "선택 위임"),
        O::Skipped => text(r.locale, "Skipped", "건너뜀"),
        O::ResearchOrPrototypeRequired { .. } => {
            text(r.locale, "Further evidence required", "추가 근거 필요")
        }
        O::ReconsiderationRequested => text(r.locale, "Reconsideration requested", "재검토 요청됨"),
    };
    let title = basis
        .alternatives
        .first()
        .filter(|first| {
            basis
                .alternatives
                .iter()
                .all(|a| a.choice_id == first.choice_id)
                && !first.choice_summary.trim().is_empty()
        })
        .map(|alternative| alternative.choice_summary.as_str())
        .or(basis.problem.as_deref());
    let body_id = format!("learning-{}", candidate.candidate_id);
    html.push_str(&format!(
        "<div class=\"learning-reading\" data-candidate-id=\"{}\" data-work-id=\"{work}\" data-statement-role=\"session-candidate\"><details class=\"record-box related-learning\"><summary><h3 data-toc-entry data-toc-target=\"{body_id}\"><span class=\"related-card-title\"{}>{}</span><span class=\"record-strip\"><span class=\"related-card-kind\">{}</span> {state}</span></h3></summary><div class=\"learning-candidate-inspection\" id=\"{body_id}\" tabindex=\"-1\">",
        candidate.candidate_id,
        if title.is_some() { " lang=\"\"" } else { "" },
        escape(title.unwrap_or(text(r.locale, "Recorded learning", "기록된 학습"))),
        text(r.locale, "Learning", "학습")
    ));
    if let Some(problem) = &basis.problem {
        html.push_str(&format!(
            "<blockquote class=\"related-opening-question\" lang=\"\">{}</blockquote>",
            escape(problem)
        ));
    }
    html.push_str("<div class=\"related-opening-response\">");
    if let O::Selected { selections, .. } = &basis.selection_outcome {
        html.push_str(&format!(
            "<p><strong>{}</strong></p><ul>",
            text(r.locale, "Selected alternatives", "선택한 대안")
        ));
        for selection in selections {
            let alternative = basis.alternatives.iter().find(|a| {
                a.choice_id == selection.choice_id && a.alternative_id == selection.alternative_id
            });
            if let Some(alternative) = alternative {
                html.push_str(&format!(
                    "<li lang=\"\">{}</li>",
                    escape(&alternative.alternative_summary)
                ));
            } else {
                list_item(
                    html,
                    text(
                        r.locale,
                        "Selected alternative content unavailable",
                        "선택한 대안 내용 이용 불가",
                    ),
                );
            }
        }
        html.push_str("</ul>");
    }
    render_response_origin(html, r, candidate.latest_learning_response_origin);
    render_opening_rationale(html, r, basis.latest_user_rationale.as_deref());
    html.push_str("</div>");
    html.push_str(&format!(
        "<p class=\"source-note\">{}</p>",
        text(
            r.locale,
            "This is a session learning record of participation and implementation choices.",
            "학습 참여와 구현 선택을 담은 세션 기록입니다."
        )
    ));
    html.push_str(&format!(
        "<details class=\"record-box learning-originals\"><summary>{}</summary><div>",
        text(
            r.locale,
            "Learning alternatives, feedback and evidence",
            "학습 대안, 피드백 및 근거"
        )
    ));
    html.push_str("<dl>");
    definition(
        html,
        text(r.locale, "Content representation", "내용 표현"),
        text(
            r.locale,
            "Retained quotations in their original language",
            "원래 언어로 보존된 인용",
        ),
    );
    definition(
        html,
        text(r.locale, "Availability", "이용 가능성"),
        match basis.availability {
            volicord_projections::LearningExplanationAvailability::Available => {
                text(r.locale, "Available", "이용 가능")
            }
            volicord_projections::LearningExplanationAvailability::Degraded => text(
                r.locale,
                "Degraded; inspect the gaps below",
                "부분 이용 가능; 아래 빈틈 확인",
            ),
            volicord_projections::LearningExplanationAvailability::Unavailable => {
                text(r.locale, "Unavailable", "이용 불가")
            }
        },
    );
    html.push_str("</dl>");
    html.push_str("<ul>");
    for fact in &basis.established_facts {
        list_item(html, fact);
    }
    html.push_str("</ul>");
    for alternative in &basis.alternatives {
        html.push_str("<details><summary>");
        html.push_str(&escape(&format!(
            "{}: {}",
            alternative.choice_summary, alternative.alternative_summary
        )));
        html.push_str("</summary><ul>");
        for consequence in &alternative.technical_consequences {
            list_item(html, consequence);
        }
        html.push_str("</ul></details>");
    }
    html.push_str("<dl>");
    definition(
        html,
        text(r.locale, "Agent feedback", "에이전트 피드백"),
        basis.latest_agent_feedback.as_deref().unwrap_or(text(
            r.locale,
            "Not recorded",
            "기록되지 않음",
        )),
    );
    if let Some(recommendation) = &basis.latest_agent_recommendation {
        definition(
            html,
            text(r.locale, "Agent recommendation", "에이전트 권고"),
            &recommendation.rationale,
        );
    }
    html.push_str("</dl><ul>");
    for reason in basis
        .availability_reasons
        .iter()
        .chain(&basis.remaining_uncertainty)
    {
        list_item(html, reason);
    }
    html.push_str("</ul><details><summary>");
    html.push_str(text(
        r.locale,
        "Inspect retained rounds and grounding",
        "보존된 라운드와 근거 확인",
    ));
    html.push_str("</summary><pre>");
    html.push_str(&escape(&format!(
        "Candidate {} revision {:?}\n{basis:?}\n{:?}",
        candidate.candidate_id, candidate.revision, candidate.learning_deliberation
    )));
    html.push_str("</pre></details></div></details></div></details></div>");
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod reading_tests;

pub(super) fn failed_report_badge<'a>(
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
