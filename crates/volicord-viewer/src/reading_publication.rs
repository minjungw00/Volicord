//! Publication and repository comparison status shared by reading surfaces.
use super::{publication_scope, ReaderAnswers};
use crate::render::presentation::{escape, observation_time, text};
use crate::render::{ViewerLocale, ViewerRequest};
use volicord_context::TimestampMicros;

pub(super) fn render_publication_metadata(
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
        text(r.locale, "Compared with the local repository", "로컬 저장소와 비교"),
        repository_comparison_label(r.locale, answers.applicability.repository_comparison)
    ));
    render_applicability(html, r, answers, snapshot, false);
    if related_decision {
        html.push_str(&format!("<p class=\"decision-state-note\">{}</p>",text(r.locale,"Decision applicability describes the recorded choice; repository comparison describes the explanation’s code basis. These are independent states.","결정 적용 상태는 기록된 선택의 효력을, 저장소 비교 상태는 설명의 코드 기준을 나타냅니다. 두 상태는 서로 별개입니다.")));
    }
    html.push_str("</details>");
}

pub(super) fn limitation_label(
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

pub(super) fn comparison_label(
    locale: ViewerLocale,
    snapshot: bool,
    state: volicord_projections::RepositoryComparisonState,
) -> &'static str {
    use volicord_projections::RepositoryComparisonState as C;
    match (snapshot, state) {
        (true, C::VerifiedAtRead) => text(
            locale,
            "This explanation’s snapshot matched the local repository at the recorded comparison time below. This file performs no current or remote check.",
            "아래 기록된 비교 시각에 이 설명의 스냅샷이 로컬 저장소와 일치했습니다. 이 파일은 현재 상태나 원격 최신성을 검사하지 않습니다.",
        ),
        (false, C::VerifiedAtRead) => text(
            locale,
            "This explanation’s snapshot matched the local repository at this read. Remote freshness was not checked.",
            "이번 읽기에서 이 설명의 스냅샷이 로컬 저장소와 일치했습니다. 원격 최신성은 확인하지 않았습니다.",
        ),
        (_, C::Changed) => text(
            locale,
            "The local repository differs from this explanation’s snapshot. The comparison includes files, directory boundaries and Git metadata. Code change and semantic impact are undetermined.",
            "로컬 저장소가 이 설명의 스냅샷과 다릅니다. 파일·디렉터리 범위와 Git 정보가 비교에 포함됩니다. 코드 변경 여부와 설명에 미친 영향은 확인이 필요합니다.",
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

pub(in crate::render) fn repository_comparison_label(
    locale: ViewerLocale,
    state: volicord_projections::RepositoryComparisonState,
) -> &'static str {
    use volicord_projections::RepositoryComparisonState as C;
    match state {
        C::VerifiedAtRead => text(
            locale,
            "Explanation repository evidence matches",
            "설명의 저장소 근거 일치",
        ),
        C::Changed => text(
            locale,
            "Explanation repository evidence differs",
            "설명의 저장소 근거 다름",
        ),
        C::Unavailable => text(
            locale,
            "Explanation repository comparison unavailable",
            "설명의 저장소 근거 비교 불가",
        ),
        C::NotChecked => text(
            locale,
            "Explanation snapshot unchecked",
            "이 설명의 스냅샷 미비교",
        ),
    }
}

pub(in crate::render) fn repository_comparison_key(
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

pub(in crate::render) fn render_live_comparison_copy(html: &mut String, locale: ViewerLocale) {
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

pub(in crate::render) fn repository_comparison_icon() -> &'static str {
    "<svg class=\"comparison-icon\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M8 5V3H3v13h3M8 7h13v14H8z\"/><path data-comparison-icon=\"verified_at_read\" d=\"m11 14 2 2 5-5\"/><path data-comparison-icon=\"changed\" d=\"m12 11 5 5m0-5-5 5\"/><path data-comparison-icon=\"unavailable\" d=\"M14.5 10v5m0 2v1\"/><path data-comparison-icon=\"not_checked\" d=\"M11 14h7\"/></svg>"
}

pub(super) fn publication_state_label(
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

pub(super) fn render_applicability(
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

pub(super) fn explanation_diagnostic(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
) {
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
