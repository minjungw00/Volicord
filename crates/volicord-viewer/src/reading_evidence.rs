//! Claim evidence, retained Source excerpts, and their live and native controls.
use super::diagrams::{diagram_source_contexts, diagram_source_origins, diagram_source_returns};
use super::publication::{comparison_label, limitation_label};
use super::{
    answer_title, content_language_tag, document_anchor, empty_state, escape, percent_encode,
    publication_scope, reader_claim_anchor, source_point_anchor, text, timestamp_label,
    ReaderAnswers, TimestampMicros, ViewerLocale, ViewerRequest,
};
use std::fmt::Write as _;
use volicord_projections::{
    ArticleLayer, ExplanationCitation, ExplanationProvenance, ExplanationSourceExcerpt,
    QuestionAnswer,
};

pub(super) fn reader_citations(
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

pub(super) fn document_evidence_availability(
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
pub(super) fn reader_inline_citations(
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

/// Reuse only the admitted heading in this publication, with its content language.
pub(super) fn evidence_question(r: &ViewerRequest, answers: &ReaderAnswers<'_>) -> String {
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

pub(super) fn render_evidence_index(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
) {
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

pub(super) fn render_source_scope(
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

#[derive(Clone, Copy)]
struct SourcePoint<'a> {
    r: &'a ViewerRequest,
    answers: &'a ReaderAnswers<'a>,
    provenance: &'a ExplanationProvenance,
    answer: &'a QuestionAnswer,
    c: &'a ExplanationCitation,
    availability: Option<&'a volicord_projections::SourceRangeAvailability>,
    unavailable_range: Option<&'a volicord_projections::SourceRangeAvailability>,
    excerpt: Option<&'a ExplanationSourceExcerpt>,
    index: usize,
    n: usize,
    anchor: &'a str,
    range: &'a str,
    point_key: &'a str,
    code_key: usize,
    snapshot: bool,
}

impl SourcePoint<'_> {
    fn render_claim(self, html: &mut String) {
        let Self {
            r,
            answers,
            provenance,
            answer,
            c,
            excerpt,
            index,
            n,
            anchor,
            range,
            point_key,
            code_key,
            snapshot,
            ..
        } = self;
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
                answers.references.without_decisions().for_request(r),
            )
        } else {
            escape(claim)
        };
        let selected_question = evidence_question(r, answers);
        html.push_str(&format!("<section class=\"source-point\" id=\"{}\" data-point-key=\"{point_key}\" data-code-key=\"{code_key}\" data-origin=\"{}\" data-source-id=\"{}\" data-range-sha256=\"{}\" data-citation-binding=\"{}\" data-cited-code=\"{range}\" data-source-metadata=\"{anchor}-observation-data\" data-unit-index=\"{index}\" data-citation-index=\"{n}\" tabindex=\"-1\"{}><div class=\"point-bar reading-panel-header\"><strong>{}</strong><a class=\"return panel-close\" href=\"#{}\" aria-label=\"{}\">×</a><span class=\"point-counter\">{} · {} {}/{}</span></div><p class=\"point-title\">{}</p><p class=\"evidence-context-label\">{}</p><div class=\"evidence-claim\" lang=\"{}\">{}</div><p class=\"evidence-selection-context\" hidden></p>",anchor,reader_claim_anchor(answers,index),escape(&c.source_id),escape(&c.range_sha256),escape(&serde_json::to_string(c).unwrap_or_default()),publication_scope(answers),text(r.locale,"Evidence","근거"),reader_claim_anchor(answers,index),text(r.locale,"Return to explanation","설명으로 돌아가기"),answer_title(&answer.question,r.locale),text(r.locale,"Source","근거"),n+1,answer.citations.len(),selected_question,text(r.locale,"Selected explanation","선택한 설명"),escape(&content_language_tag(&provenance.language)),selected_claim));
        if selected_claim != escape(claim) {
            html.push_str(&format!(
                "<template class=\"claim-format\">{selected_claim}</template>"
            ));
        }
        diagram_source_origins(html, answers, index, n);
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
            html.push_str(&format!(
                "<p class=\"source-note source-stream\">{} · {} {}–{} · bytes {}–{} · {}: {}</p>",
                escape(&c.field),
                text(r.locale, "Command output lines", "명령 출력 행"),
                c.start_line,
                c.end_line,
                c.start_byte,
                c.end_byte,
                text(r.locale, "Source observed at", "근거 관측 시각"),
                escape(&observed)
            ));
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
            if let Some(deadline) = self
                .availability
                .and_then(|range| range.expires_at_unix_micros)
            {
                html.push_str(&format!(
                    "<span class=\"source-deadline\" hidden data-expires-at=\"{deadline}\"></span>"
                ));
            }
        }
        html.push_str(&format!("<div data-statement-role=\"generated-interpretation\" data-question=\"{}\" data-paragraph=\"{}\" data-claim-start=\"{}\" data-claim-end=\"{}\"></div>",escape(&answer.question),index+1,c.claim_start_byte,c.claim_end_byte));

        html.push_str(&format!("<span class=\"claim-quote\" hidden>{}</span><details class=\"evidence-original evidence-connected-context evidence-disclosure\"><summary>{}</summary><blockquote lang=\"{}\">{}</blockquote></details>",escape(claim),text(r.locale,"Connected body passage","연결된 본문 문장"),escape(&content_language_tag(&provenance.language)),selected_claim));
        if excerpt.is_none() {
            if let Some(status) = self.unavailable_range {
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
    }

    fn render_payload(self, payloads: &mut String, selected_styles: &mut String, pane: &str) {
        let Self {
            r,
            answers,
            c,
            excerpt,
            anchor,
            range,
            point_key,
            code_key,
            ..
        } = self;
        let Some(e) = excerpt else { return };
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
            crate::source_highlight::origin_language(e.code_origin.as_ref()).or_else(|| {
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
            syntax
                .map(|s| s.label())
                .unwrap_or(text(r.locale, "Plain text", "일반 텍스트")),
            text(
                r.locale,
                "Observed cited range · syntax colors are a reading aid",
                "관측된 인용 범위 · 구문 색상은 읽기 보조 표시"
            )
        ));
        let mut source_lines = String::new();
        for (line, _) in e.text.split_inclusive('\n').enumerate() {
            write!(
                source_lines,
                "<span data-line=\"{}\"></span>",
                c.start_line + line
            )
            .expect("writing to a String");
        }
        write!(
            payloads,
            "<pre class=\"code-region\" tabindex=\"0\" role=\"region\" aria-label=\"{}: {}:{}–{}\">\
             <span class=\"source-line-numbers\" aria-hidden=\"true\">{source_lines}</span>\
             <code lang=\"\" data-syntax=\"{}\">{}</code></pre>",
            text(r.locale, "Original Source", "Source 원문"),
            escape(&c.locator),
            c.start_line,
            e.displayed_end_line,
            syntax.map(|s| s.key()).unwrap_or("plain"),
            crate::source_highlight::html(&e.text, syntax),
        )
        .expect("writing to a String");
        if e.omitted_utf8_bytes > 0 {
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
        payloads.push_str("</details>");
    }

    fn render_metadata(self, html: &mut String, included_bytes: usize) {
        let Self {
            r,
            answers,
            provenance,
            answer,
            c,
            excerpt,
            index,
            n,
            anchor,
            point_key,
            snapshot,
            ..
        } = self;
        let mut context = String::new();
        html.push_str(&format!("<details class=\"source-metadata evidence-disclosure\" id=\"{anchor}-observation-data\" data-point-key=\"{point_key}\" data-source-context=\"{anchor}\" data-source-id=\"{}\"{}><summary>{}</summary>",escape(&c.source_id),publication_scope(answers),text(r.locale,"Observation information and limits","관측 정보와 한계")));
        context.push_str(&format!(
            "<p class=\"source-note\">{}</p>",
            citation_use_label(r.locale, c.use_kind)
        ));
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
                            && b.use_kind == volicord_projections::ExplanationSourceUse::BeforeCode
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
            let pages = self
                .availability
                .map_or(&[][..], |range| range.citation_pages.as_slice());
            let pages = serde_json::to_string(pages).expect("citation page digests serialize");
            html.push_str(&format!("<div class=\"citation-inspection\" data-citation-url=\"{}\" data-citation-pages=\"{}\" data-publication-id=\"{}\" data-realization=\"{}\" data-unit=\"{}\" data-citation=\"{}\"><p class=\"source-note citation-status\" role=\"status\"></p><button type=\"button\" class=\"citation-read\">{}</button></div>",
            escape(&endpoint),escape(&pages),escape(provenance.publication_id.as_deref().unwrap_or("")),escape(&provenance.realization_fingerprint),index,n,
            text(r.locale,"Read permitted cited bytes (up to 4,096)","허용된 인용 바이트 읽기 (최대 4,096)")));
        } else {
            html.push_str(&format!("<p class=\"source-note\">{}</p>",text(r.locale,
            "Offline: only the displayed bytes are included. Additional omitted evidence cannot be retrieved from this document.",
            "오프라인: 표시된 바이트만 포함됩니다. 이 문서에서는 추가 생략 근거를 가져올 수 없습니다.")));
        }

        html.push_str(&format!("<details class=\"source-context\"><summary>{}</summary>{context}<p class=\"source-note\">{}: {} / {} UTF-8 bytes · {}</p></details>",
        text(r.locale,"Observation scope and limits", "관측 범위와 한계"),text(r.locale,"Included unique cited text", "포함된 고유 인용 텍스트"),
        included_bytes,volicord_projections::EXPLANATION_SOURCE_EXCERPT_BYTE_LIMIT,if snapshot {text(r.locale,"Offline: embedded windows only", "오프라인: 포함된 범위만 제공")} else {text(r.locale,"Live citation pages: up to 4,096 bytes", "실시간 인용 페이지: 최대 4,096바이트")}));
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
        html.push_str("</details>");
    }
}

pub(super) fn render_source_excerpts(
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
    use std::collections::{btree_map::Entry, BTreeMap};
    let mut excerpts = BTreeMap::new();
    let mut included_bytes = 0;
    for excerpt in &answers.source_excerpts {
        included_bytes += excerpt.text.len();
        excerpts
            .entry(excerpt.citation.source_range_binding())
            .or_insert(excerpt);
    }
    let mut available = BTreeMap::new();
    let mut unavailable = BTreeMap::new();
    for entry in &answers.applicability.source_ranges {
        if entry.available {
            available
                .entry((entry.unit_index, entry.citation_index))
                .or_insert(entry);
        } else {
            unavailable
                .entry(entry.citation.source_range_binding())
                .or_insert(entry);
        }
    }
    let mut seen = BTreeMap::new();
    let mut payloads = String::new();
    let mut metadata_blocks = String::new();
    let mut selected_styles = String::new();
    diagram_source_contexts(html, &mut selected_styles, r, answers);
    for (index, answer) in answers.prose.iter().enumerate() {
        for (n, c) in answer.citations.iter().enumerate() {
            let anchor = source_point_anchor(answers, index, n);
            let binding = c.source_range_binding();
            let excerpt = excerpts.get(&binding).copied();
            let next_key = seen.len();
            let ((code_key, range), first_payload) = match seen.entry(binding) {
                Entry::Occupied(existing) => (existing.into_mut(), false),
                Entry::Vacant(slot) => {
                    let encoded =
                        serde_json::to_string(&binding).expect("Source range identity serializes");
                    let hash = volicord_projections::explanation_text_hash(&encoded);
                    let range = format!(
                        "reader-{}-source-{}",
                        answers.namespace,
                        hash.trim_start_matches("sha256:")
                    );
                    (slot.insert((next_key, range)), true)
                }
            };
            let code_key = *code_key;
            let point_key = format!("{index}-{n}");
            let point = SourcePoint {
                r,
                answers,
                provenance,
                answer,
                c,
                availability: available
                    .get(&(index, n))
                    .copied()
                    .filter(|entry| &entry.citation == c),
                unavailable_range: unavailable.get(&binding).copied(),
                excerpt,
                index,
                n,
                anchor: &anchor,
                range,
                point_key: &point_key,
                code_key,
                snapshot,
            };
            point.render_claim(html);
            if first_payload {
                point.render_payload(&mut payloads, &mut selected_styles, &pane);
            }
            point.render_metadata(&mut metadata_blocks, included_bytes);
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
