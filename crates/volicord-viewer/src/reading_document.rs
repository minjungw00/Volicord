//! Article layout, contents, and the original-record section.
use super::notices::reading_warning;
use super::verification::{has_current_failure_notice, render_verification};
use super::*;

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
                delivery: if snapshot {
                    ReadingDelivery::Snapshot(&included)
                } else {
                    ReadingDelivery::Live
                },
                decisions: None,
            },
            ..DocumentAttachments::default()
        },
    );
}
#[derive(Default)]
pub(super) struct DocumentAttachments<'a> {
    pub(super) records: &'a str,
    pub(super) related: &'a str,
    pub(super) related_outline: Outline,
    pub(super) references: ReferenceTargets<'a>,
    pub(super) work_has_delegated_response: bool,
    pub(super) snapshot_return: Option<SnapshotWorkReturn>,
}

#[derive(Clone, Copy)]
pub(super) enum SnapshotWorkReturn {
    Row(ContextItemId),
    Catalogue,
}

pub(super) fn render_document(
    html: &mut String,
    r: &ViewerRequest,
    answers: &volicord_projections::QuestionAnswers,
    work: Option<&UnderstandingWork>,
    attachments: DocumentAttachments<'_>,
) {
    let answers = ReaderAnswers::article(answers, r, work).with_references(attachments.references);
    render_document_body(html, r, &answers, work, attachments);
}

pub(super) fn work_supporting_section(
    answers: &ReaderAnswers<'_>,
    section: &ArticleSection,
) -> bool {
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
    let snapshot = answers.references.delivery.is_snapshot();
    let (reading_sections, supporting_sections) = split_document_sections(answers);
    let current = answers.provenance.is_some();
    let back_id = if work.is_some() { "works" } else { "overview" };
    let back_label = document_back_label(r.locale, work.is_some());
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
        if snapshot { format!("#{back_id}") } else { escape(&document_return_url(r, work.is_some())) }));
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
        if let Some(goal) = work.and_then(|w| w.reading.goal.original_text.as_deref()) {
            if !goal.is_empty()
                && answers
                    .work_summary
                    .as_ref()
                    .is_none_or(|s| s.provenance.is_none())
            {
                html.push_str(&format!("<details open class=\"recorded-reading\" data-reading-fallback=\"original-goal\"><summary>{}</summary><blockquote lang=\"\" data-statement-role=\"verified-canonical\">{}</blockquote></details>",
                    text(r.locale, "Original instructions · quotation", "원래 지시 · 인용"), escape(goal)));
            }
        }
    }
    if let Some(w) = work {
        if attachments.snapshot_return.is_some() {
            html.push_str(&format!(
                "<p class=\"source-note\" data-snapshot-work-scope>{}</p>",
                text(
                    r.locale,
                    "The behavior and checks described here apply to the recorded repository and environment.",
                    "설명의 동작과 검증 결과는 기록된 저장소와 실행 환경을 기준으로 합니다.",
                )
            ));
        }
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
    html.push_str("</section>");
    if let Some(return_to) = attachments.snapshot_return {
        let (target, label) = match return_to {
            SnapshotWorkReturn::Row(work) => (
                format!("#row-{work}"),
                text(
                    r.locale,
                    "Back to this Work in the list",
                    "목록의 이 작업으로 돌아가기",
                ),
            ),
            SnapshotWorkReturn::Catalogue => (
                "#works".into(),
                text(r.locale, "Back to Work list", "작업 목록으로 돌아가기"),
            ),
        };
        html.push_str(&format!(
            "<footer class=\"work-list-return\"><a class=\"button\" href=\"{target}\">{label}</a></footer>"
        ));
    }
    html.push_str("</article>");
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
        w.reading
            .verification_report
            .warnings()
            .unresolved_failures()
            .map(|(_, check)| &check.original),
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
