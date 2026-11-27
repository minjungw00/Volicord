//! Purpose-oriented sections shared by live and whole-snapshot rendering.
use super::*;
use crate::authored_text::{code_only, ReadingDelivery, ReferenceTargets};
use crate::ViewerView;
use std::collections::{BTreeMap, BTreeSet};
use volicord_projections::{ArticleLayer, ArticleSection, ProjectUnderstanding};

#[path = "reading_diagrams.rs"]
mod diagrams;
use diagrams::render_diagrams;
#[path = "reading_document.rs"]
mod document;
#[cfg(test)]
use document::render_answers;
use document::{render_document, work_supporting_section, DocumentAttachments};
#[path = "reading_notices.rs"]
mod notices;
use notices::opening_context;
#[path = "reading_evidence.rs"]
mod evidence;
use evidence::{
    document_evidence_availability, reader_citations, reader_inline_citations,
    render_evidence_index, render_source_excerpts, render_source_scope,
};
#[path = "reading_outline.rs"]
mod outline;
use outline::{Group as OutlineGroup, Outline};
#[path = "reading_publication.rs"]
pub(super) mod publication;
use publication::{
    explanation_diagnostic, publication_state_label, render_applicability,
    render_publication_metadata,
};
#[path = "reading_related.rs"]
mod related;
use related::{decision_detail, learning_card, related_learning, RelatedReading};

#[path = "work_timeline.rs"]
mod work_timeline;

#[path = "reading_verification.rs"]
mod verification;
pub(super) use verification::failed_report_badge;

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
        w.reading
            .verification_report
            .warnings()
            .unresolved_failures()
            .map(|(_, check)| &check.original),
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
    delivery: ReadingDelivery<'_>,
) {
    let snapshot = delivery.is_snapshot();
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
        delivery,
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
    delivery: ReadingDelivery<'_>,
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
                delivery,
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
    overview_read: Option<&ProjectUnderstanding>,
) -> Result<(), ViewerError> {
    match &r.view {
        ViewerView::Overview => {
            let understanding =
                overview_read.ok_or_else(|| ViewerError::new("Overview read unavailable"))?;
            overview(html, r, p, understanding, false);
        }
        ViewerView::Work { work: Some(_) } | ViewerView::WorkContext { .. } => {
            if let Some(w) = &p.selected_work {
                work_detail(html, r, p, w, ReadingDelivery::Live);
            }
        }
        ViewerView::Work { work: None }
        | ViewerView::WorkPage { .. }
        | ViewerView::WorkFilter { .. }
        | ViewerView::WorkQuery { .. } => {
            super::catalogue::index(html, r, p)?;
        }
        ViewerView::RepositoryExplanation => {
            repository_explanation(html, r, p, ReadingDelivery::Live)
        }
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
        work_detail(html, r, p, w, ReadingDelivery::Snapshot(&included));
    }
    repository_explanation(
        html,
        r,
        &p.for_repository_reading(),
        ReadingDelivery::Snapshot(&included),
    );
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
