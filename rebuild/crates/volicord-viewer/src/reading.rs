//! Purpose-oriented sections shared by live and whole-snapshot rendering.
use super::*;
use crate::authored_text::{code_only, ReferenceTargets};
use crate::ViewerView;
use std::collections::{BTreeMap, BTreeSet};
use volicord_projections::{ArticleLayer, ArticleSection};

#[path = "reading_diagrams.rs"]
mod diagrams;
use diagrams::render_diagrams;
#[path = "reading_evidence.rs"]
mod evidence;
use evidence::{
    document_evidence_availability, reader_citations, reader_inline_citations,
    render_evidence_index, render_source_excerpts, render_source_scope,
};
#[path = "reading_outline.rs"]
mod outline;
use outline::{Group as OutlineGroup, Outline};
#[path = "reading_related.rs"]
mod related;
use related::{decision_detail, learning_card, related_learning, RelatedReading};

#[path = "work_timeline.rs"]
mod work_timeline;

#[path = "reading_verification.rs"]
mod verification;
use verification::render_verification;

use super::presentation::reader_url as url;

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
    html.push_str(&format!("<article class=\"work-card\" data-work-id=\"{}\" data-work-state=\"{}\"{}><div class=\"work-card-heading\"><h3 lang=\"{}\" data-title-basis=\"{}\">{}</h3>{}</div>",w.work_item_id,work_state_key(w.state),publication_attributes,escape(&language),basis,escape(&title),work_state_badge(w.state,r.locale)));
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
    format!("<span class=\"work-badge work-state-badge\" data-state=\"{}\"><span class=\"state-dot\" aria-hidden=\"true\"></span>{}</span>",work_state_key(state),understanding_work_state_label(state,locale))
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
    references: ReferenceTargets<'a>,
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
            references: ReferenceTargets::default(),
        }
    }
    fn with_references(mut self, references: ReferenceTargets<'a>) -> Self {
        self.references = references;
        self
    }
    fn publication<'b>(
        &'b self,
        answers: &'b volicord_projections::QuestionAnswers,
        scope: &str,
    ) -> ReaderAnswers<'b> {
        ReaderAnswers::new(answers, self.project, &self.subject, &self.language, scope)
            .with_references(self.references)
    }
}
fn reader_claim_anchor(answers: &ReaderAnswers<'_>, index: usize) -> String {
    format!("reader-{}-p{}", answers.namespace, index + 1)
}
fn source_point_anchor(answers: &ReaderAnswers<'_>, unit: usize, citation: usize) -> String {
    format!("{}-c{}", reader_claim_anchor(answers, unit), citation + 1)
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
    reader_unit_with_heading(html, r, answers, index, None);
}

struct SectionHeading<'a> {
    level: u8,
    outline: Option<(&'a mut Outline, OutlineGroup)>,
    label: Option<&'a str>,
}

fn reader_unit_with_heading(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
    heading: Option<SectionHeading<'_>>,
) {
    let answer = &answers.prose[index];
    let references = answers.references.for_request(r);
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
        crate::authored_text::with_actions(&answer.text, references, &actions)
    } else {
        None
    };
    let tag = if answer.question == "SectionHeading" {
        if let Some(heading) = &heading {
            match heading.level {
                3 => "h3",
                4 => "h4",
                5 => "h5",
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
    let section_number = if answer.question == "SectionHeading" {
        answers
            .sections
            .iter()
            .take(volicord_projections::article_supporting_start(
                &answers.sections,
            ))
            .filter(|section| !work_supporting_section(answers, section))
            .filter(|section| section.heading_index.is_some())
            .position(|section| section.heading_index == Some(index))
            .map(|number| format!(" data-section-number=\"{:02}\"", number + 1))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let content = formatted.unwrap_or_else(|| {
        if let Some(label) = heading.as_ref().and_then(|heading| heading.label) {
            return escape(label);
        }
        if matches!(
            answer.role,
            volicord_projections::AnswerRole::GeneratedInterpretation
        ) {
            crate::authored_text::inline(&answer.text, references)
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
    let mut outline_target = String::new();
    let mut outline_entry = "";
    if answer.question == "SectionHeading" {
        if let Some(SectionHeading {
            level,
            outline: Some((outline, group)),
            label,
        }) = heading
        {
            outline_entry = " data-toc-entry";
            if level <= 3 {
                let outline_label = if let Some(label) = label {
                    escape(label)
                } else if matches!(
                    answer.role,
                    volicord_projections::AnswerRole::GeneratedInterpretation
                ) {
                    code_only(&answer.text)
                } else {
                    content.clone()
                };
                let target = outline.heading(answers, group, level, outline_label);
                outline_target = format!(" id=\"{target}\" tabindex=\"-1\"");
            }
        }
    }
    html.push_str(&format!("<{tag}{outline_target} class=\"unit-text\"{outline_entry} data-question=\"{}\" lang=\"{}\" data-content-language=\"{}\">{}</{tag}>",escape(&answer.question),escape(&content_language_tag(language)),escape(language),content));
    reader_inline_citations(html, r, answers, index);
    html.push_str(&format!("</{outer}>"));
}

enum ArticleHeadings<'a> {
    Outline(&'a mut Outline, OutlineGroup, u8),
    RelatedDecision,
}

fn render_article_sections<'a>(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    sections: impl IntoIterator<Item = &'a ArticleSection>,
    work: bool,
    snapshot: bool,
    mut headings: ArticleHeadings<'_>,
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
            let in_outline = matches!(headings, ArticleHeadings::Outline(..));
            let heading_label = if in_outline && authored.eq_ignore_ascii_case(parent) {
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
            let (level, outline) = match &mut headings {
                ArticleHeadings::Outline(outline, group, level) => {
                    (*level, Some((&mut **outline, *group)))
                }
                ArticleHeadings::RelatedDecision => {
                    let supporting = answers
                        .sections
                        .iter()
                        .skip(volicord_projections::article_supporting_start(
                            &answers.sections,
                        ))
                        .any(|section| section.heading_index == Some(index));
                    (if supporting { 5 } else { 4 }, None)
                }
            };
            reader_unit_with_heading(
                html,
                r,
                answers,
                index,
                Some(SectionHeading {
                    level,
                    outline,
                    label: heading_label,
                }),
            );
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
            if is_caption {
                let flow_step = answer.question == "FlowStep";
                if flow_step {
                    html.push_str("<li>");
                }
                render_diagrams(
                    html,
                    r,
                    answers,
                    index,
                    snapshot,
                    matches!(headings, ArticleHeadings::RelatedDecision),
                );
                if flow_step {
                    html.push_str("</li>");
                }
            } else {
                reader_unit(html, r, answers, index);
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
#[cfg(test)]
pub(super) fn render_answers(
    html: &mut String,
    r: &ViewerRequest,
    answers: &volicord_projections::QuestionAnswers,
    work: Option<&UnderstandingWork>,
    snapshot: bool,
) {
    let included = BTreeSet::new();
    render_document(
        html,
        r,
        answers,
        work,
        DocumentAttachments {
            references: ReferenceTargets {
                snapshot_works: snapshot.then_some(&included),
                decisions: None,
            },
            ..DocumentAttachments::default()
        },
    );
}
#[derive(Default)]
struct DocumentAttachments<'a> {
    records: &'a str,
    related: &'a str,
    related_outline: Outline,
    references: ReferenceTargets<'a>,
    work_has_delegated_response: bool,
}

fn render_document(
    html: &mut String,
    r: &ViewerRequest,
    answers: &volicord_projections::QuestionAnswers,
    work: Option<&UnderstandingWork>,
    attachments: DocumentAttachments<'_>,
) {
    let subject = work.map_or_else(
        || "repository".into(),
        |w| format!("work:{}", w.work_item_id),
    );
    let answers = ReaderAnswers::new(
        answers,
        r.project_id,
        &subject,
        &r.requested_language,
        "article",
    )
    .with_references(attachments.references);
    render_document_body(html, r, &answers, work, attachments);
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
    attachments: DocumentAttachments<'_>,
) {
    let snapshot = answers.references.snapshot_works.is_some();
    let (reading_sections, supporting_sections) = split_document_sections(answers);
    let current = answers.provenance.is_some();
    let (back_view, back_id, back_label) = if work.is_some() {
        (
            r.view.list_return(),
            "works",
            text(r.locale, "← Work list", "← 작업 목록"),
        )
    } else {
        (
            ViewerView::Overview,
            "overview",
            text(r.locale, "← Overview", "← 개요"),
        )
    };
    let mut outline = Outline::default();
    let work_attributes = work
        .map(|w| {
            format!(
                " data-work-layout=\"grouped\" data-work-id=\"{}\" data-work-state=\"{}\"",
                w.work_item_id,
                work_state_key(w.state)
            )
        })
        .unwrap_or_default();
    html.push_str(&format!(
        "<article class=\"doc\" data-reading-layout=\"grouped\"{work_attributes}>"
    ));
    let contents_offset = html.len();
    html.push_str(&format!("<p class=\"breadcrumb\"><a href=\"{}\">{back_label}</a></p><section class=\"work-reading-group\" data-reading-group=\"work\"><header class=\"doc-head\">",
        if snapshot { format!("#{back_id}") } else {
            let mut target=url(r,&back_view);
            if let ViewerView::WorkContext {work,..}=&r.view { if !target.contains("work=") { target.push_str(&format!("#row-{work}")); } }
            escape(&target)
        }));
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
    } else {
        html.push_str(&format!(
            "<h1 data-title-basis=\"neutral-label\" lang=\"{}\">{}</h1>",
            locale_key(r.locale),
            if work.is_some() {
                text(r.locale, "Recorded Work", "작업 기록")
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
        html.push_str(&format!("<div id=\"{}\" tabindex=\"-1\"{}><p class=\"lead\" data-question=\"Synopsis\" lang=\"{}\" data-content-language=\"{}\">{}</p></div>",reader_claim_anchor(answers,index),publication_scope(answers),escape(&content_language_tag(&r.requested_language)),escape(&r.requested_language),crate::authored_text::inline(&lead.text, answers.references.for_request(r))));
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
    } else {
        render_publication_metadata(html, r, answers, snapshot, false);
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
    opening_context(html, r, answers, work, None);
    explanation_diagnostic(html, r, answers);
    document_evidence_availability(html, r, answers);
    html.push_str(&format!("<h2 class=\"reading-group-heading\" data-toc-group-heading id=\"{}\" tabindex=\"-1\">{}</h2>",document_anchor(answers,"reading"),if work.is_some() {text(r.locale,"Work explanation","작업 설명")} else {text(r.locale,"Repository explanation","저장소 설명")}));
    html.push_str(&format!(
        "<div id=\"{}\" class=\"work-section-stack\" tabindex=\"-1\">",
        document_anchor(answers, "reading-body")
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
        ArticleHeadings::Outline(&mut outline, OutlineGroup::Work, 3),
    );
    html.push_str("</div>");
    if !attachments.related.is_empty() {
        let label = related_decisions_and_learning_label(r.locale);
        html.push_str(&format!("</section><section class=\"work-reading-group\" data-reading-group=\"decisions\" id=\"{}\" tabindex=\"-1\" aria-label=\"{label}\">",document_anchor(answers,"decisions")));
        html.push_str("<section class=\"reading-section related-decisions\">");
        html.push_str(&format!(
            "<h2 class=\"reading-group-heading\" data-toc-group-heading>{label}</h2>"
        ));
        html.push_str(attachments.related);
        outline.append(attachments.related_outline);
        html.push_str("</section>");
    }
    start_reading_group(
        html,
        answers,
        "checks",
        text(r.locale, "Verification and limits", "검증과 한계"),
    );
    render_document_checks(
        html,
        r,
        answers,
        work,
        &supporting_sections,
        snapshot,
        &mut outline,
    );
    start_reading_group(
        html,
        answers,
        "records",
        text(r.locale, "Original records and evidence", "원문과 근거"),
    );
    render_document_records(html, r, answers, work, attachments.records, snapshot);
    html.push_str("</section></article>");
    html.insert_str(contents_offset, &outline.render(r, answers, work.is_some()));
    // Every Source pane is a sibling of the reading article. On narrow
    // screens the article becomes inert while its selected pane is open.
    // This includes independently admitted summaries in the header or audit.
    if let Some(summary) = &answers.work_summary {
        render_source_excerpts(html, r, &answers.publication(summary, "summary"), snapshot);
    }
    render_source_excerpts(html, r, answers, snapshot);
}

fn start_reading_group(html: &mut String, answers: &ReaderAnswers<'_>, group: &str, label: &str) {
    html.push_str(&format!("</section><section class=\"work-reading-group\" data-reading-group=\"{group}\" id=\"{}\" tabindex=\"-1\" aria-label=\"{label}\"><h2 class=\"reading-group-heading\" data-toc-group-heading>{label}</h2>",document_anchor(answers, group)));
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
    supporting_sections: &[&ArticleSection],
    snapshot: bool,
    outline: &mut Outline,
) {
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
                    ArticleHeadings::Outline(outline, OutlineGroup::Checks, 3),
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
        let authored_heading = supporting_sections[offset].heading_index.is_some();
        html.push_str(&format!(
            "<section class=\"reading-section {class}\" id=\"{}\" tabindex=\"-1\">",
            document_anchor(answers, &anchor)
        ));
        if !authored_heading {
            render_layer_heading(html, answers, outline, title);
        }
        render_article_sections(
            html,
            r,
            answers,
            supporting_sections[offset..end].iter().copied(),
            work.is_some(),
            snapshot,
            ArticleHeadings::Outline(
                outline,
                OutlineGroup::Checks,
                if authored_heading { 3 } else { 4 },
            ),
        );
        html.push_str("</section>");
        offset = end;
    }
    if has_verification && !authored_verification {
        html.push_str(&format!(
            "<section class=\"reading-section verification-reading\" id=\"{}\" tabindex=\"-1\">",
            document_anchor(answers, "verification")
        ));
        render_layer_heading(
            html,
            answers,
            outline,
            text(r.locale, "Verification report", "검증 보고"),
        );
        if let Some(w) = work {
            verification::render_digest(html, r, answers, &w.reading.verification_report);
            html.push_str(&format!("<p class=\"verification-records-return\"><a class=\"evidence-link paragraph-evidence-action\" href=\"#{}\">{}</a></p>",document_anchor(answers,"verification-originals"),text(r.locale,"Inspect original verification records","검증 원문에서 개별 기록 확인")));
        }
        html.push_str("</section>");
    }
    if !has_verification && !authored_verification {
        html.push_str(&format!("<p class=\"reading-group-empty\">{}</p>",text(r.locale,"No separate verification explanation or report is recorded in this section. This does not establish that checks ran or passed.","이 영역에 별도의 검증 설명이나 보고가 기록되지 않았습니다. 검사를 실행했거나 통과했다는 뜻은 아닙니다.")));
    }
    if limit_groups == 0 {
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

fn render_layer_heading(
    html: &mut String,
    answers: &ReaderAnswers<'_>,
    outline: &mut Outline,
    title: &str,
) {
    let target = outline.heading(answers, OutlineGroup::Checks, 3, title.into());
    html.push_str(&format!("<h3 id=\"{target}\" tabindex=\"-1\" class=\"reading-layer-heading\" data-toc-entry>{title}</h3>"));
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
        work_state_key(w.state),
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
    if current {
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
        render_verification(html, r, answers, &w.reading.verification_report);
        html.push_str(&format!("<details id=\"{}\" data-verification-work=\"{}\"><summary>{}</summary><pre>{}</pre></details>",document_anchor(answers,"full-verification"),w.work_item_id,text(r.locale,"Complete verification read model (JSON)","전체 검증 읽기 모델 (JSON)"),escape(&serde_json::to_string_pretty(&w.reading.verification_report).unwrap_or_default())));

        html.push_str("</div></details>");
    }
}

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
            let unresolved =
                verification::indexed_unresolved_failures(&w.reading.verification_report)
                    .collect::<Vec<_>>();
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
            let visible_count = unresolved
                .partition_point(|(index, _)| *index < verification::INDIVIDUAL_REPORT_LIMIT);
            for (index, check) in &unresolved[..visible_count] {
                let target = verification::check_target(answers, *index, check);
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

pub(super) fn repository_comparison_key(
    state: volicord_projections::RepositoryComparisonState,
) -> &'static str {
    use volicord_projections::RepositoryComparisonState as C;
    match state {
        C::VerifiedAtRead => "verified_at_read",
        C::Changed => "changed",
        C::Unavailable => "unavailable",
        C::NotChecked => "not_checked",
    }
}

pub(super) fn render_live_comparison_copy(html: &mut String, locale: ViewerLocale) {
    use volicord_projections::RepositoryComparisonState as C;
    html.push_str("<template data-live-comparison-copy>");
    for state in [C::VerifiedAtRead, C::Changed, C::Unavailable, C::NotChecked] {
        html.push_str(&format!(
            "<span data-comparison-state=\"{}\" data-status=\"{}\" data-detail=\"{}\"></span>",
            repository_comparison_key(state),
            escape(repository_comparison_label(locale, state)),
            escape(comparison_label(locale, false, state)),
        ));
    }
    html.push_str("</template>");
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
        repository_comparison_key(basis.repository_comparison),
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
    snapshot_works: Option<&BTreeSet<ContextItemId>>,
) {
    let snapshot = snapshot_works.is_some();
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
    let decision_answers = decisions
        .iter()
        .map(|d| related::decision_answers(r, &d.decision))
        .collect::<Vec<_>>();
    let decisions = decisions
        .into_iter()
        .zip(&decision_answers)
        .map(|(d, answer)| (d, related::decision_reader(r, w.work_item_id, d, answer)))
        .collect::<Vec<_>>();
    let decision_targets = decisions
        .iter()
        .map(|(d, reader)| {
            (
                d.decision.decision_id,
                related::decision_body_anchor(reader),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let references = ReferenceTargets {
        snapshot_works,
        decisions: Some(&decision_targets),
    };
    let mut related = RelatedReading::default();
    for (d, reader) in decisions {
        decision_detail(
            &mut related,
            r,
            d,
            p,
            w.work_item_id,
            reader.with_references(references),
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
        DocumentAttachments {
            records: &records,
            related: &related.body,
            related_outline: related.outline,
            references,
            work_has_delegated_response,
        },
    );
    html.push_str(&related.sources);
    html.push_str("</section>");
}

fn repository_explanation(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    snapshot_works: Option<&BTreeSet<ContextItemId>>,
) {
    html.push_str("<section class=\"snapshot-page\" id=\"repository-explanation\" aria-label=\"Repository explanation\">");
    let answers = volicord_projections::explanation_answers(
        &p.repository_explanations,
        &r.requested_language,
        r.locale.fixed(),
    );
    render_document(
        html,
        r,
        &answers,
        None,
        DocumentAttachments {
            references: ReferenceTargets {
                snapshot_works,
                decisions: None,
            },
            ..DocumentAttachments::default()
        },
    );
    html.push_str("</section>");
}

pub(super) fn surface(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
) -> Result<(), ViewerError> {
    match &r.view {
        ViewerView::Overview => overview(html, r, p, u, false),
        ViewerView::Work { work: Some(_) } | ViewerView::WorkContext { .. } => {
            if let Some(w) = &p.selected_work {
                work_detail(html, r, p, w, None);
            }
        }
        ViewerView::Work { work: None }
        | ViewerView::WorkPage { .. }
        | ViewerView::WorkFilter { .. }
        | ViewerView::WorkQuery { .. } => {
            let catalogue = p
                .work_catalogue
                .as_ref()
                .ok_or_else(|| ViewerError::new("Work catalogue projection unavailable"))?;
            super::catalogue::index(html, r, p, catalogue);
        }
        ViewerView::RepositoryExplanation => repository_explanation(html, r, p, None),
    }
    Ok(())
}
pub(super) fn snapshot(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
) {
    overview(html, r, p, u, true);
    snapshot_work_index(html, r, p);
    let mut included = BTreeSet::new();
    let works = p
        .work_history
        .iter()
        .chain(p.selected_work.iter())
        .chain(&u.work_overview.current.items)
        .chain(&u.work_overview.completed.items)
        .chain(&u.work_overview.remaining.items)
        .chain(&u.work_overview.next_steps.items)
        .filter(|w| included.insert(w.work_item_id))
        .collect::<Vec<_>>();
    for w in works {
        work_detail(html, r, p, w, Some(&included));
    }
    repository_explanation(html, r, &p.for_repository_reading(), Some(&included));
}
fn snapshot_work_index(html: &mut String, r: &ViewerRequest, p: &ProjectProjection) {
    html.push_str(
        "<section class=\"snapshot-page\" id=\"works\"><p class=\"eyebrow\">VOLICORD / WORK</p>",
    );
    html.push_str(&format!("<h1 class=\"index-title\">{}</h1><p class=\"intro index-intro\">{}</p><div class=\"work-list\">",text(r.locale,"Work","작업"),text(r.locale,"Read the work and its recorded progress.","작업의 내용과 진행 현황을 확인합니다.")));
    for w in &p.work_history {
        work_summary(html, r, w, true);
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
