//! Related Decision and Learning reading, scoped to one exact Work.
use super::*;

fn render_related_summary(
    html: &mut String,
    outline: &mut Outline,
    target: &str,
    summary_id: Option<&str>,
    title: String,
    kind: &str,
    status: &str,
) {
    html.push_str("<summary");
    if let Some(id) = summary_id {
        html.push_str(&format!(" id=\"{id}\""));
    }
    html.push_str(&format!("><h3 data-toc-entry data-toc-target=\"{target}\">{title}<span class=\"record-strip\"><span class=\"related-card-kind\">{kind}</span> {status}</span></h3></summary>"));
    outline.related_card(target, title);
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

fn render_recorded_choice(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    d: &volicord_projections::UnderstandingDecision,
) {
    html.push_str(&format!("<section class=\"reading-section recorded-choice\" id=\"{}\" tabindex=\"-1\" data-statement-role=\"verified-canonical\">", document_anchor(answers,"choice")));
    heading(
        html,
        4,
        text(
            r.locale,
            "Recorded choice and reasons",
            "기록된 선택과 이유",
        ),
    );
    if let Some(question) = &d.decision.question_context {
        heading(html, 5, text(r.locale, "The question", "질문"));
        html.push_str(&format!(
            "<blockquote lang=\"\">{}</blockquote>",
            escape(&question.prompt)
        ));
    }
    heading(
        html,
        5,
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
        5,
        text(
            r.locale,
            "Recorded agent recommendation",
            "기록된 에이전트 권고",
        ),
    );
    if let Some(fact) = answers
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
    heading(html, 5, text(r.locale, "Recorded choice", "기록된 선택"));
    html.push_str(&format!(
        "<p>{}</p>",
        escape(&decision_choice_attribution(&d.decision, r.locale))
    ));
    if let Some(reason) = &d.reading.user_rationale.original_text {
        heading(
            html,
            5,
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

pub(super) fn decision_reader<'a>(
    r: &ViewerRequest,
    work: ContextItemId,
    d: &volicord_projections::UnderstandingDecision,
    answers: &'a volicord_projections::QuestionAnswers,
) -> ReaderAnswers<'a> {
    ReaderAnswers::new(
        answers,
        r.project_id,
        &format!("work:{work}/decision:{}", d.decision.decision_id),
        &r.requested_language,
        "article",
    )
}

pub(super) fn decision_body_anchor(reader: &ReaderAnswers<'_>) -> String {
    document_anchor(reader, "reading")
}

#[derive(Default)]
pub(super) struct RelatedReading {
    pub(super) body: String,
    pub(super) sources: String,
    pub(super) outline: Outline,
}

pub(super) fn decision_detail(
    related: &mut RelatedReading,
    r: &ViewerRequest,
    d: &volicord_projections::UnderstandingDecision,
    p: &ProjectProjection,
    work: ContextItemId,
    reader: ReaderAnswers<'_>,
) {
    let snapshot = reader.references.delivery.is_snapshot();
    let RelatedReading {
        body: html,
        sources,
        outline,
    } = related;
    html.push_str(&format!("<section id=\"work-{work}-decision-{}\" class=\"decision-reading\" tabindex=\"-1\" data-decision-id=\"{}\" data-decision-scope=\"{}\">", d.decision.decision_id, d.decision.decision_id, decision_scope_key(d.decision.work_scope)));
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
    let body_id = decision_body_anchor(&reader);
    // The outline targets the hidden body, so native fragment navigation also
    // opens this exact Decision. Its summary retains the compact title/state.
    let title = format!(
        "<span class=\"related-card-title\" lang=\"{}\"{}>{}</span>",
        if heading.is_some() {
            escape(&content_language_tag(&r.requested_language))
        } else {
            String::new()
        },
        publication_scope(&reader),
        escape(&title)
    );
    html.push_str("<details class=\"record-box related-decision\">");
    render_related_summary(
        html,
        outline,
        &body_id,
        Some(&heading_id),
        title,
        text(r.locale, "Decision", "결정"),
        brief_decision_state_label(d.decision.state, r.locale),
    );
    html.push_str(&format!(
        "<div class=\"related-decision-body\" data-related-decision=\"{}\" id=\"{body_id}\" tabindex=\"-1\">",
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
    html.push_str("</div><div class=\"decision-disclosures\">");
    render_publication_metadata(html, r, &reader, snapshot, true);
    let mut synopsis = reader
        .prose
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.question == "Synopsis")
        .peekable();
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
    html.push_str("</div>");
    opening_context(html, r, &reader, None, Some(d));
    explanation_diagnostic(html, r, &reader);
    document_evidence_availability(html, r, &reader);
    for (index, _) in reader
        .prose
        .iter()
        .enumerate()
        .filter(|(_, a)| a.question == "ExplanationAvailability")
    {
        reader_unit(html, r, &reader, index);
    }
    render_article_sections(
        html,
        r,
        &reader,
        &reader.sections,
        false,
        snapshot,
        ArticleHeadings::RelatedDecision,
    );
    html.push_str(&format!("<details class=\"record-box decision-originals\"><summary>{}</summary><div id=\"{}\" tabindex=\"-1\">",text(r.locale,"Decision originals and evidence","결정 원문과 근거"),document_anchor(&reader,"audit")));
    render_recorded_choice(html, r, &reader, d);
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

pub(super) fn related_learning(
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

pub(super) fn learning_card(
    related: &mut RelatedReading,
    r: &ViewerRequest,
    work: ContextItemId,
    candidate: &volicord_projections::CandidateInspection,
    basis: &volicord_projections::LearningExplanationBasis,
    work_explanation: Option<&str>,
) {
    let RelatedReading {
        body: html,
        outline,
        ..
    } = related;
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
    let title = format!(
        "<span class=\"related-card-title\"{}>{}</span>",
        if title.is_some() { " lang=\"\"" } else { "" },
        escape(title.unwrap_or(text(r.locale, "Recorded learning", "기록된 학습")))
    );
    html.push_str(&format!(
        "<div class=\"learning-reading\" data-candidate-id=\"{}\" data-work-id=\"{work}\" data-statement-role=\"session-candidate\"><details class=\"record-box related-learning\">",
        candidate.candidate_id
    ));
    render_related_summary(
        html,
        outline,
        &body_id,
        None,
        title,
        text(r.locale, "Learning", "학습"),
        state,
    );
    html.push_str(&format!(
        "<div class=\"learning-candidate-inspection\" id=\"{body_id}\" tabindex=\"-1\">"
    ));
    html.push_str(&format!(
        "<p class=\"source-note\">{}</p>",
        text(
            r.locale,
            "The question, choice and rationale below are original quotations.",
            "아래 질문과 선택, 근거는 기록된 언어로 제공합니다."
        )
    ));
    if let Some(anchor) = work_explanation {
        html.push_str(&format!(
            "<p><a class=\"learning-work-context\" href=\"#{}\">{}</a></p>",
            escape(anchor),
            text(
                r.locale,
                "Read the Work explanation for context",
                "작업 설명에서 배경 읽기"
            )
        ));
    }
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
