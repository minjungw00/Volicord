//! Format-specific markup for the shared generated document.
use super::*;

pub(super) fn render_markdown(
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) -> String {
    let work_targets = document_work_targets(body);
    let mut output = String::new();
    output.push_str("# ");
    output.push_str(&escape_markdown(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("\n\n");
    for section in &body.sections {
        if section.role == DocumentSectionRole::Evidence && section.key == "timeline" {
            output.push_str("## ");
            output.push_str(&escape_markdown(&bounded_rendered_field(
                &section.title,
                "section title",
                locale,
            )));
            let count = section
                .claims
                .iter()
                .filter(|claim| {
                    claim.identity.starts_with("checkpoint:") && claim.identity.ends_with(":work")
                })
                .count();
            output.push_str(&match locale {
                FixedLocale::English => {
                    format!("\n\nThis document includes {count} Checkpoint records. ")
                }
                FixedLocale::Korean => format!("\n\n이 문서의 체크포인트 기록은 {count}개입니다. "),
            });
            let path = if matches!(
                &metadata.narrative_realization,
                NarrativeRealizationState::FixedLocale
            ) {
                fixed(locale,
                    "Read their original directions and verification in the matching HTML or the audit JSON from `--with-audit`.",
                    "당시 지시와 검증은 같은 HTML 문서 또는 `--with-audit`로 내보낸 감사 JSON에서 확인할 수 있습니다.")
            } else {
                fixed(locale,
                    "Read their original directions and verification in the HTML with the same plan and body fingerprints.",
                    "당시 지시와 검증은 계획과 본문 지문이 같은 HTML에서 확인할 수 있습니다.")
            };
            output.push_str(path);
            output.push_str("\n\n");
            continue;
        }
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("<details><summary>");
            output.push_str(&escape_html(evidence_heading(section, locale)));
            output.push_str("</summary>\n\n");
        }
        output.push_str("## ");
        output.push_str(&escape_markdown(&bounded_rendered_field(
            &section.title,
            "section title",
            locale,
        )));
        output.push_str("\n\n");
        if section.claims.is_empty() {
            output.push_str(empty_section_label(&section.key, locale));
            output.push_str("\n\n");
        }
        for claim in &section.claims {
            if let Some(id) = claim_work_target(claim, &work_targets) {
                output.push_str(&format!("<a id=\"work-{id}\"></a>\n\n"));
            }
            output.push_str("- ");
            if claim.explicit_inference {
                output.push_str("**[");
                output.push_str(fixed(locale, "Inference", "추론"));
                output.push_str("]** ");
            }
            output.push_str(&render_markdown_claim(
                &bounded_rendered_field(&claim.text, "claim text", locale),
                if section.role == DocumentSectionRole::Reading {
                    Some((&work_targets, locale))
                } else {
                    None
                },
            ));
            if !claim.uncertainty.is_empty() {
                output.push_str("  \n  ");
                output.push_str(fixed(
                    locale,
                    "Known limit or uncertainty: ",
                    "알려진 한계 또는 불확실성: ",
                ));
                output.push_str(&escape_markdown(&bounded_rendered_field(
                    &claim.uncertainty.join("; "),
                    "claim uncertainty",
                    locale,
                )));
            }
            output.push('\n');
        }
        output.push('\n');
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("\n</details>\n\n");
        }
    }
    render_metadata_markdown(&mut output, metadata, body, locale);
    output
}

pub(super) fn render_html(
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) -> String {
    let work_targets = document_work_targets(body);
    let mut output = String::from("<!doctype html><html lang=\"");
    output.push_str(&metadata.html_language_tag);
    output.push_str(
        "\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><style>body{font-family:system-ui,sans-serif;max-width:72rem;margin:2rem auto;padding:0 1rem;line-height:1.5;color:#17202a}dl{display:grid;grid-template-columns:max-content 1fr;gap:.25rem 1rem}dt{font-weight:700}.claim{border-left:.3rem solid #667085;padding:.6rem 1rem;margin:.75rem 0;background:#f8fafc}.claim p{white-space:pre-wrap;overflow-wrap:anywhere}.basis,.uncertainty,.audit-meta{color:#475467;font-size:.92rem}.inference{font-weight:700;color:#9a3412}.audit{margin-top:2rem;border-top:1px solid #d0d5dd;padding-top:1rem}.audit>summary{cursor:pointer;font-weight:700}.audit-claim{padding:.5rem 0;border-top:1px solid #e4e7ec}code{overflow-wrap:anywhere}</style><title>",
    );
    output.push_str(&escape_html(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("</title></head><body><main><h1>");
    output.push_str(&escape_html(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("</h1>");
    for section in &body.sections {
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("<details class=\"supporting-evidence\"><summary>");
            output.push_str(&escape_html(evidence_heading(section, locale)));
            output.push_str("</summary>");
        }
        output.push_str("<section data-section=\"");
        output.push_str(&escape_html(&bounded_rendered_field(
            &section.key,
            "section identity",
            locale,
        )));
        output.push_str("\"><h2>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &section.title,
            "section title",
            locale,
        )));
        output.push_str("</h2>");
        if section.claims.is_empty() {
            output.push_str("<p>");
            output.push_str(&escape_html(empty_section_label(&section.key, locale)));
            output.push_str("</p>");
        }
        for claim in &section.claims {
            if let Some(id) = claim_work_target(claim, &work_targets) {
                output.push_str(&format!("<article class=\"claim\" id=\"work-{id}\">"));
            } else {
                output.push_str("<article class=\"claim\">");
            }
            if claim.explicit_inference {
                output.push_str("<span class=\"inference\">[");
                output.push_str(&escape_html(fixed(locale, "Inference", "추론")));
                output.push_str("]</span> ");
            }
            let mut fenced = false;
            for paragraph in claim.text.split("\n\n") {
                output.push_str("<p>");
                for line in paragraph.split_inclusive('\n') {
                    if line.starts_with("```") {
                        fenced = if fenced { line.trim() != "```" } else { true };
                        output.push_str(&escape_html(line));
                    } else if !fenced && section.role == DocumentSectionRole::Reading {
                        output.push_str(&render_work_references(line, &work_targets, locale, true));
                    } else {
                        output.push_str(&escape_html(line));
                    }
                }
                output.push_str("</p>");
            }
            if !claim.uncertainty.is_empty() {
                output.push_str("<div class=\"uncertainty\"><strong>");
                output.push_str(&escape_html(fixed(
                    locale,
                    "Known limit or uncertainty:",
                    "알려진 한계 또는 불확실성:",
                )));
                output.push_str("</strong> ");
                output.push_str(&escape_html(&bounded_rendered_field(
                    &claim.uncertainty.join("; "),
                    "claim uncertainty",
                    locale,
                )));
                output.push_str("</div>");
            }
            output.push_str("</article>");
        }
        output.push_str("</section>");
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("</details>");
        }
    }
    render_metadata_html(&mut output, metadata, body, locale);
    output.push_str("</main></body></html>\n");
    output
}

fn render_metadata_markdown(
    output: &mut String,
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) {
    output.push_str("## ");
    output.push_str(fixed(
        locale,
        "Grounding and audit appendix",
        "Grounding 및 감사 부록",
    ));
    output.push_str("\n\n");
    let sources = [
        SourceFreshness::Current,
        SourceFreshness::Stale,
        SourceFreshness::Unavailable,
        SourceFreshness::Unknown,
    ]
    .into_iter()
    .map(|state| {
        let count = metadata
            .used_sources
            .iter()
            .filter(|source| source.freshness == state)
            .count();
        format!("{}={count}", source_freshness_label(state, locale))
    })
    .collect::<Vec<_>>()
    .join(", ");
    for (label, value) in [
        (
            fixed(locale, "metadata version", "메타데이터 버전"),
            metadata.format_version.to_string(),
        ),
        (
            fixed(locale, "canonical revision", "정식 리비전"),
            metadata.canonical_revision.to_string(),
        ),
        (
            fixed(locale, "requested language", "요청 언어"),
            metadata.requested_language.clone(),
        ),
        (
            fixed(locale, "generator", "생성기"),
            generator_label(&metadata.generator),
        ),
        (
            fixed(locale, "narrative realization", "서술 실현"),
            narrative_realization_label(&metadata.narrative_realization, locale),
        ),
        (fixed(locale, "used Sources", "사용한 Source"), sources),
        (
            fixed(locale, "included Decisions", "포함된 결정"),
            metadata.included_decisions.len().to_string(),
        ),
        (
            fixed(locale, "Analysis Snapshots", "분석 스냅샷"),
            metadata.analysis_snapshots.len().to_string(),
        ),
        (
            fixed(locale, "explanation publications", "설명 게시"),
            metadata.explanations.len().to_string(),
        ),
        (
            fixed(locale, "capability coverage", "기능 범위"),
            coverage_summary(&metadata.capability_coverage, locale),
        ),
        (
            fixed(locale, "known gaps", "알려진 빈틈"),
            gap_summary(&metadata.capability_gaps, locale),
        ),
        (
            fixed(locale, "omissions", "생략"),
            omission_summary(&metadata.omissions, locale),
        ),
    ] {
        output.push_str("- **");
        output.push_str(label);
        output.push_str(":** ");
        output.push_str(&escape_markdown(&bounded_rendered_field(
            &value,
            "metadata value",
            locale,
        )));
        output.push('\n');
    }
    output.push('\n');
    if !metadata.explanations.is_empty() {
        output.push_str(fixed(
            locale,
            "Generator identities for explanations are self-reported. The publication records indicate whether semantic approval has been established.\n\n",
            "설명 생성기 식별 정보는 자체 보고입니다. 의미 검토의 승인 여부는 게시 기록에 표시됩니다.\n\n",
        ));
    }
    let claims = body
        .sections
        .iter()
        .flat_map(|section| &section.claims)
        .collect::<Vec<_>>();
    let source_grounded = claims
        .iter()
        .filter(|claim| !claim.source_basis.is_empty())
        .count();
    let decision_grounded = claims
        .iter()
        .filter(|claim| !claim.decision_basis.is_empty())
        .count();
    let analysis_grounded = claims
        .iter()
        .filter(|claim| !claim.analysis_basis.is_empty())
        .count();
    let inferred = claims
        .iter()
        .filter(|claim| claim.explicit_inference)
        .count();
    let historical = claims
        .iter()
        .filter(|claim| !claim.historical_uncertainty.is_empty())
        .count();
    output.push_str("### ");
    output.push_str(fixed(locale, "Grounding summary", "Grounding 요약"));
    output.push_str("\n\n");
    output.push_str(&format!(
        "- {}={}; {}={}; {}={}; {}={}; {}={}; {}={}\n",
        fixed(locale, "claims", "주장"),
        claims.len(),
        fixed(locale, "Source-grounded", "Source 근거"),
        source_grounded,
        fixed(locale, "Decision-grounded", "Decision 근거"),
        decision_grounded,
        fixed(locale, "Analysis-grounded", "Analysis 근거"),
        analysis_grounded,
        fixed(locale, "explicit inferences", "명시적 추론"),
        inferred,
        fixed(locale, "historical ambiguity records", "과거 모호성 기록"),
        historical,
    ));
    let detail = match metadata.narrative_realization {
        NarrativeRealizationState::HostRealized { .. } => fixed(
            locale,
            "- For detailed evidence, use the HTML audit disclosure with the matching plan and body fingerprints above.\n",
            "- 상세 근거는 위의 계획 및 본문 지문이 일치하는 HTML의 감사 부록에서 확인할 수 있습니다.\n",
        ),
        _ => fixed(
            locale,
            "- For detailed claim and publication evidence, use the HTML audit disclosure or export Markdown with `--with-audit`. The audit JSON includes the structured `GeneratedDocument.body` and its publication metadata.\n",
            "- 주장별 상세 근거와 게시 이력은 HTML 감사 부록에서 확인하거나 `--with-audit`로 Markdown과 함께 내보낼 수 있습니다. 감사 JSON은 구조화된 `GeneratedDocument.body`와 게시 메타데이터를 담습니다.\n",
        ),
    };
    output.push_str(detail);
    output.push('\n');
}

fn render_metadata_html(
    output: &mut String,
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) {
    output.push_str("<details class=\"audit\" data-section=\"grounding-audit\"><summary>");
    output.push_str(&escape_html(fixed(
        locale,
        "Grounding and audit appendix",
        "Grounding 및 감사 부록",
    )));
    output.push_str("</summary><p class=\"audit-meta\">");
    output.push_str(&escape_html(fixed(
        locale,
        "Bounded technical basis for this document.",
        "이 문서의 범위 제한 기술 근거입니다.",
    )));
    output.push_str("</p><dl>");
    for (label, value) in metadata_pairs(metadata, locale) {
        output.push_str("<dt>");
        output.push_str(&escape_html(label));
        output.push_str("</dt><dd>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &value,
            "metadata value",
            locale,
        )));
        output.push_str("</dd>");
    }
    output.push_str("</dl>");
    for explanation in &metadata.explanations {
        output.push_str(&format!(
            "<pre class=\"explanation-provenance\">{}</pre>",
            escape_html(&format!("{explanation:?}"))
        ));
    }
    output.push_str("<h3>");
    output.push_str(&escape_html(fixed(
        locale,
        "Direct claim basis",
        "직접 주장 근거",
    )));
    output.push_str("</h3>");
    for claim in body.sections.iter().flat_map(|section| &section.claims) {
        output.push_str("<article class=\"audit-claim\" data-claim-id=\"");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim.identity,
            "claim identity",
            locale,
        )));
        output.push_str("\"><strong>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim.identity,
            "claim identity",
            locale,
        )));
        output.push_str("</strong> · ");
        output.push_str(claim_class_label(claim.class, locale));
        output.push_str("<div class=\"basis\">");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim_basis(claim),
            "claim basis",
            locale,
        )));
        output.push_str("</div>");
        if !claim.historical_uncertainty.is_empty() {
            output.push_str("<div class=\"uncertainty\"><strong>");
            output.push_str(&escape_html(fixed(
                locale,
                "Resolved Question ambiguity:",
                "해결된 Question 모호성:",
            )));
            output.push_str("</strong> ");
            output.push_str(&escape_html(&bounded_rendered_field(
                &claim.historical_uncertainty.join("; "),
                "historical claim uncertainty",
                locale,
            )));
            output.push_str("</div>");
        }
        output.push_str("</article>");
    }
    output.push_str("</details>");
}
