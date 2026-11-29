//! Human rendering for explanation, evidence and verification output.
use super::*;

pub(super) fn render_verification_report(
    stdout: &mut dyn Write,
    report: &Value,
    locale: CliLocale,
) -> Result<(), Error> {
    let ko = matches!(locale, CliLocale::Korean);
    write_line(
        stdout,
        if ko {
            "검증 보고 · 실행과 assertion은 별개"
        } else {
            "Verification report · process exit is separate from assertions"
        },
    )?;
    for check in report["checks"].as_array().into_iter().flatten().take(64) {
        write_line(
            stdout,
            format!(
                "  {}@{} verification[{}] · {} · {} · {}",
                check["original"]["checkpoint_id"].as_str().unwrap_or(""),
                check["original"]["checkpoint_revision"],
                check["original"]["verification_index"],
                check["reported_at_unix_micros"],
                check["reported_state"].as_str().unwrap_or("unknown"),
                check["applicability"].as_str().unwrap_or("unknown")
            ),
        )?;
        if check["scoped_run"]["state"] == "observed" {
            let run = &check["scoped_run"]["value"];
            write_line(
                stdout,
                format!(
                    "    Check {} · {} · operator assertion {} · {}",
                    run["declaration"]["key"].as_str().unwrap_or(""),
                    run["declaration"]["purpose"].as_str().unwrap_or(""),
                    run["assertion_state"].as_str().unwrap_or("not_observed"),
                    run["declaration"]["assertion"].as_str().unwrap_or("")
                ),
            )?;
            write_line(stdout,format!("    Declared coverage {} · declared environment {} · sampled artifacts {} · comparison {}",run["declaration"]["coverage"],run["declaration"]["environment"],run["target_unchanged_during_run"],check["retest_comparison"]))?;
        }
        if let Some(quote) = check["original_outcome"].as_str() {
            write_line(
                stdout,
                format!(
                    "    {}: {quote}",
                    if ko {
                        "원래 보고 인용"
                    } else {
                        "Original report quotation"
                    }
                ),
            )?;
        }
    }
    for execution in report["executions"]
        .as_array()
        .into_iter()
        .flatten()
        .take(32)
    {
        write_line(
            stdout,
            format!(
                "  {} · Source {}@{} · {} · exit {} · {} · body {}",
                execution["command_label"].as_str().unwrap_or(""),
                execution["source_id"].as_str().unwrap_or(""),
                execution["source_revision"],
                execution["recorded_at_unix_micros"],
                execution["exit_code"],
                execution["termination"].as_str().unwrap_or("unknown"),
                execution["body_state"].as_str().unwrap_or("unknown")
            ),
        )?;
        if execution["observation"]["state"] == "observed" {
            let o = &execution["observation"]["value"];
            write_line(
                stdout,
                format!(
                    "    {} → {} · {} · analysis {} · {}",
                    o["started_at_unix_micros"],
                    o["ended_at_unix_micros"],
                    o["operation_id"].as_str().unwrap_or(""),
                    o["analysis_snapshot_id"].as_str().unwrap_or(""),
                    o["target_state"].as_str().unwrap_or("unknown")
                ),
            )?;
        }
    }
    let checks = report["checks"].as_array().map_or(0, Vec::len);
    let runs = report["executions"].as_array().map_or(0, Vec::len);
    write_line(
        stdout,
        format!(
            "{}: checks {checks} / executions {runs}; displayed {}/{}. {}",
            if ko { "전체" } else { "Total" },
            checks.min(64),
            runs.min(32),
            if ko {
                "종료 코드 0만으로 assertion은 미확인입니다. 현재 전체 트리 coverage는 미확인입니다. 명시적 검증 보고와 비교는 자체 근거를 유지합니다. 전체 원본: --json / canonical_inspect / work source read."
            } else {
                "Exit zero alone establishes no assertion. Current whole-tree coverage is unestablished. Explicit check reports and comparisons retain their own basis. Full originals: --json / canonical_inspect / work source read."
            }
        ),
    )
}

pub(super) fn render_repository_answer(
    stdout: &mut dyn Write,
    answers: &Value,
    locale: CliLocale,
) -> Result<(), Error> {
    write_line(
        stdout,
        format!(
            "{}: {}",
            if matches!(locale, CliLocale::English) {
                "Explanation state"
            } else {
                "설명 상태"
            },
            answers["explanation_state"]
                .as_str()
                .unwrap_or("unavailable")
        ),
    )?;
    render_field(
        stdout,
        if matches!(locale, CliLocale::English) {
            "Repository explanation"
        } else {
            "저장소 설명"
        },
        &json!({"answers":answers}),
        0,
        locale,
    )?;
    if let Some(diagnostic) = answers["diagnostic"].as_str() {
        write_line(stdout, diagnostic)?;
    }
    Ok(())
}

pub(super) fn render_analysis_summary(
    value: &Value,
    locale: CliLocale,
    stdout: &mut dyn Write,
) -> Result<(), Error> {
    let label = |en, ko| match locale {
        CliLocale::English => en,
        CliLocale::Korean => ko,
    };
    let summary = &value["human_summary"];
    let word = |value: &Value| value.as_str().unwrap_or("unknown").to_owned();
    let language = |value: &Value| {
        if let Some(name) = value["name"].as_str() {
            return name.to_owned();
        }
        match value["kind"].as_str().unwrap_or("repository") {
            "rust" => "Rust",
            "python" => "Python",
            "java" => "Java",
            "java_script" => "JavaScript",
            "type_script" => "TypeScript",
            "c" => "C",
            "cpp" => "C++",
            "go" => "Go",
            other => other,
        }
        .to_owned()
    };
    write_line(
        stdout,
        format!(
            "{}: {}",
            label("Scope", "분석 범위"),
            value["repository_scope"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    )?;
    write_line(
        stdout,
        format!(
            "{}: {}",
            label("Operation", "실행 상태"),
            word(&value["state"])
        ),
    )?;
    write_line(
        stdout,
        format!(
            "{}: {} {}; {} {}; {} {}; {} {}",
            label("Results", "분석 결과"),
            summary["files"],
            label("included files", "포함 파일"),
            summary["entities"],
            label("structural entities", "구조 엔터티"),
            summary["relations"],
            label("stored relations", "저장 관계"),
            summary["excluded_areas"],
            label("excluded inventory areas", "제외 inventory 영역")
        ),
    )?;
    write_line(
        stdout,
        label("Coverage (static evidence)", "분석 범위 (정적 근거)"),
    )?;
    for row in summary["coverage"].as_array().into_iter().flatten() {
        write_line(
            stdout,
            format!(
                "  {}: {} {}; structural {}; semantic {}; {} {}; {} {}",
                language(&row["language"]),
                row["files"],
                label("files", "파일"),
                word(&row["structural"]),
                word(&row["semantic"]),
                row["entities"].as_u64().unwrap_or(0),
                label("entities", "엔터티"),
                row["relations"].as_u64().unwrap_or(0),
                label("semantic relations", "의미 관계")
            ),
        )?;
    }
    if summary["omitted_coverage_count"].as_u64().unwrap_or(0) > 0 {
        write_line(
            stdout,
            format!(
                "  {}: {}; --json",
                label("Additional language coverage", "추가 언어 분석 범위"),
                summary["omitted_coverage_count"]
            ),
        )?;
    }
    let counts = summary["limitation_counts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| format!("{} {}", r["count"], word(&r["state"])))
        .collect::<Vec<_>>()
        .join(", ");
    write_line(
        stdout,
        format!(
            "{}: {}",
            label("Affected capability scopes", "영향받는 분석 영역"),
            if counts.is_empty() {
                label("none", "없음")
            } else {
                &counts
            }
        ),
    )?;
    for limit in summary["limitations"].as_array().into_iter().flatten() {
        let affected = limit["affected_areas"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        write_line(
            stdout,
            format!(
                "  {} / {} / {} / {}: {}. {} {}",
                language(&limit["language"]),
                word(&limit["area"]),
                word(&limit["capability"]),
                word(&limit["state"]),
                limit["reason"]
                    .as_str()
                    .unwrap_or(label("coverage limited", "분석 범위 제한")),
                limit["consequence"].as_str().unwrap_or(""),
                limit["usable_remainder"].as_str().unwrap_or("")
            ),
        )?;
        if !affected.is_empty() {
            write_line(
                stdout,
                format!(
                    "    {}: {} (+{}; --json)",
                    label("Affected areas", "영향 영역"),
                    affected,
                    limit["omitted_affected_area_count"]
                ),
            )?;
        }
    }
    if summary["omitted_limitation_count"].as_u64().unwrap_or(0) > 0 {
        write_line(
            stdout,
            format!(
                "  {}: {}; --json",
                label("Additional affected scopes", "추가 영향 영역"),
                summary["omitted_limitation_count"]
            ),
        )?;
    }
    if let Some(diagnostic) = value["storage_maintenance_diagnostic"].as_str() {
        write_line(
            stdout,
            label("Analysis storage maintenance", "분석 저장소 정리"),
        )?;
        write_line(stdout, terminal_explanation_text(diagnostic))?;
    }
    write_line(stdout, label(
        "Next: use the covered results; inspect --json for complete diagnostics. Restore failed prerequisites and rerun volicord analyze after source changes. Unsupported capabilities require analyzer support.",
        "다음: 사용 가능한 결과를 활용하고 전체 진단은 --json으로 확인하세요. 실패 원인을 해결하거나 소스를 변경한 뒤 volicord analyze를 실행하세요. 지원하지 않는 기능은 analyzer 지원이 필요합니다."))
}

fn terminal_explanation_text(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                format!("\\u{{{:04x}}}", ch as u32)
            } else {
                ch.to_string()
            }
        })
        .collect()
}

pub(super) fn render_field(
    stdout: &mut dyn Write,
    key: &str,
    value: &Value,
    indent: usize,
    locale: CliLocale,
) -> Result<(), Error> {
    let padding = "  ".repeat(indent);
    if value["reading_profile"] == "resume" {
        if value.get("work_item_id").is_some() {
            return render_resume_work(
                stdout,
                key,
                ResumeWorkReading::from(value),
                &padding,
                locale,
            );
        }
        if value.get("identity").is_some() {
            return render_resume_decision(stdout, key, value, &padding, locale);
        }
    }
    if let Some(answers) = value.get("answers") {
        return render_authored_reading(stdout, key, value, answers, indent, &padding, locale);
    }
    let label = field_label(key, locale);
    match value {
        Value::Null => write_line(stdout, format_args!("{padding}{label}: -")),
        Value::Bool(value) => write_line(stdout, format_args!("{padding}{label}: {value}")),
        Value::Number(value) => write_line(stdout, format_args!("{padding}{label}: {value}")),
        Value::String(value) => write_line(stdout, format_args!("{padding}{label}: {value}")),
        Value::Array(values) if values.is_empty() => {
            write_line(stdout, format_args!("{padding}{label}: -"))
        }
        Value::Array(values) => {
            write_line(stdout, format_args!("{padding}{label}:"))?;
            for item in values {
                match item {
                    Value::Object(fields) => {
                        write_line(stdout, format_args!("{padding}  -"))?;
                        if item.get("answers").is_some() || item["reading_profile"] == "resume" {
                            render_field(stdout, key, item, indent + 2, locale)?;
                        } else {
                            for (child, value) in fields {
                                render_field(stdout, child, value, indent + 2, locale)?;
                            }
                        }
                    }
                    Value::String(value) => {
                        write_line(stdout, format_args!("{padding}  - {value}"))?
                    }
                    other => write_line(stdout, format_args!("{padding}  - {other}"))?,
                }
            }
            Ok(())
        }
        Value::Object(fields) => {
            write_line(stdout, format_args!("{padding}{label}:"))?;
            for (child, value) in fields {
                render_field(stdout, child, value, indent + 1, locale)?;
            }
            Ok(())
        }
    }
}

struct ResumeWorkReading<'a> {
    article: &'a Value,
    title: Option<&'a str>,
    goal: Option<&'a str>,
    summary: Option<&'a str>,
    result: Option<&'a str>,
    facts: &'a [Value],
    next_action: &'a Value,
    has_verification_audit: bool,
}

impl<'a> From<&'a Value> for ResumeWorkReading<'a> {
    fn from(value: &'a Value) -> Self {
        let article = &value["reading_references"]["article"];
        let evidence = &value["evidence"];
        let summary = &value["reading_summary"];
        Self {
            article,
            title: value["reading_title"].as_str(),
            goal: evidence["goal"]["original_text"].as_str(),
            summary: summary["text"].as_str(),
            result: evidence["result"]["original_text"]
                .as_str()
                .filter(|_| article["explanation_state"] != "current" && summary.is_null()),
            facts: value["status_facts"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default(),
            next_action: &value["next_action"],
            has_verification_audit: value["verification_report"]["inspect"]["arguments"].is_array(),
        }
    }
}

fn render_resume_work(
    stdout: &mut dyn Write,
    key: &str,
    reading: ResumeWorkReading<'_>,
    padding: &str,
    locale: CliLocale,
) -> Result<(), Error> {
    write_line(stdout, format_args!("{padding}{key}:"))?;
    render_resume_interpretation(stdout, reading.article, locale)?;
    if let Some(title) = reading.title {
        write_line(
            stdout,
            format_args!("{padding}  {}", terminal_explanation_text(title)),
        )?;
    } else if let Some(goal) = reading.goal {
        write_line(
            stdout,
            format_args!(
                "{padding}  {}: {}",
                match locale {
                    CliLocale::English => "Recorded Goal quotation",
                    CliLocale::Korean => "기록된 목표 인용",
                },
                terminal_explanation_text(goal)
            ),
        )?;
    }
    if let Some(summary) = reading.summary {
        write_line(
            stdout,
            format_args!("{padding}  {}", terminal_explanation_text(summary)),
        )?;
    }
    render_resume_fact_heading(stdout, locale)?;
    for fact in reading
        .facts
        .iter()
        .chain(std::iter::once(reading.next_action))
    {
        if let Some(text) = fact["text"].as_str() {
            write_line(
                stdout,
                format_args!("{padding}  {}", terminal_explanation_text(text)),
            )?;
        }
    }
    if let Some(result) = reading.result {
        write_line(
            stdout,
            format_args!(
                "{padding}  {}: {}",
                match locale {
                    CliLocale::English => "Recorded result quotation (original language)",
                    CliLocale::Korean => "기록된 결과 인용 (원문 언어)",
                },
                terminal_explanation_text(result)
            ),
        )?;
    }
    if reading.has_verification_audit {
        write_line(
            stdout,
            format_args!(
                "{padding}  {}",
                match locale {
                    CliLocale::English => "Full verification audit: use --json for the exact work verification arguments.",
                    CliLocale::Korean => "전체 검증 기록: 정확한 work verification 인수는 --json으로 확인하세요.",
                }
            ),
        )?;
    }
    Ok(())
}

fn render_resume_decision(
    stdout: &mut dyn Write,
    key: &str,
    value: &Value,
    padding: &str,
    locale: CliLocale,
) -> Result<(), Error> {
    write_line(stdout, format_args!("{padding}{key}:"))?;
    render_resume_interpretation(stdout, &value["reading_reference"], locale)?;
    render_resume_fact_heading(stdout, locale)?;
    let state = match (locale, value["state"].as_str()) {
        (CliLocale::English, Some("current")) => "Decision state: current",
        (CliLocale::Korean, Some("current")) => "결정 상태: 현재 유효",
        (CliLocale::English, Some("stale_basis")) => "Decision state: stale basis",
        (CliLocale::Korean, Some("stale_basis")) => "결정 상태: 오래된 근거",
        (CliLocale::English, Some("review_required")) => "Decision state: review required",
        (CliLocale::Korean, Some("review_required")) => "결정 상태: 재검토 필요",
        (CliLocale::English, Some("superseded")) => "Decision state: superseded",
        (CliLocale::Korean, Some("superseded")) => "결정 상태: 대체됨",
        (CliLocale::English, Some("unavailable_basis")) => "Decision state: basis unavailable",
        (CliLocale::Korean, Some("unavailable_basis")) => "결정 상태: 근거 이용 불가",
        (CliLocale::English, _) => "Decision state is unavailable here; inspect --json.",
        (CliLocale::Korean, _) => "결정 상태는 --json으로 확인하세요.",
    };
    write_line(stdout, state)?;
    if let Some(prompt) = value["evidence"]["question_context"]["prompt"].as_str() {
        write_line(
            stdout,
            format_args!(
                "{padding}  {}: {}",
                match locale {
                    CliLocale::English => "Recorded question quotation",
                    CliLocale::Korean => "기록된 질문 인용",
                },
                terminal_explanation_text(prompt)
            ),
        )?;
    }
    for (field, en, ko) in [
        ("chosen_alternative_key", "User choice", "사용자 선택"),
        (
            "recommended_alternative_key",
            "Agent recommendation",
            "에이전트 권고",
        ),
    ] {
        let key = value[field].as_str();
        let label = key.and_then(|key| {
            value["displayed_alternatives"]
                .as_array()?
                .iter()
                .find(|alternative| alternative["alternative_key"] == key)?["label"]
                .as_str()
        });
        let fallback = if field == "chosen_alternative_key" {
            value["choice"].as_str()
        } else {
            None
        };
        let text = label.or(fallback).unwrap_or(match locale {
            CliLocale::English => "Exact choice detail is unavailable here; inspect --json.",
            CliLocale::Korean => "정확한 선택 상세는 --json으로 확인하세요.",
        });
        write_line(
            stdout,
            format_args!(
                "{padding}  {}: {}",
                match locale {
                    CliLocale::English => en,
                    CliLocale::Korean => ko,
                },
                terminal_explanation_text(text)
            ),
        )?;
    }
    for alternative in value["displayed_alternatives"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let (Some(label), Some(consequence)) = (
            alternative["label"].as_str(),
            alternative["expected_consequence"].as_str(),
        ) {
            write_line(
                stdout,
                format_args!(
                    "{padding}  {}: {}",
                    terminal_explanation_text(label),
                    terminal_explanation_text(consequence)
                ),
            )?;
        }
    }
    let scope = match (locale, value["work_scope"]["kind"].as_str()) {
        (CliLocale::English, Some("project_wide")) => {
            "Declared scope: this Project; this does not establish applicability everywhere."
        }
        (CliLocale::Korean, Some("project_wide")) => {
            "선언 범위: 이 프로젝트. 모든 곳의 적용 가능성을 입증하지 않습니다."
        }
        (CliLocale::English, Some("work_item")) => {
            "Declared scope: a recorded Work; use --json for the exact Work identity."
        }
        (CliLocale::Korean, Some("work_item")) => {
            "선언 범위: 기록된 작업. 정확한 작업 식별자는 --json으로 확인하세요."
        }
        (CliLocale::English, _) => "Declared Work scope is unresolved.",
        (CliLocale::Korean, _) => "선언된 작업 범위가 미해결입니다.",
    };
    write_line(stdout, scope)?;
    for (field, en, ko) in [
        (
            "user_rationale",
            "Recorded user reason quotation",
            "기록된 사용자 이유 인용",
        ),
        (
            "recommendation_rationale",
            "Recorded agent recommendation reason quotation",
            "기록된 에이전트 권고 이유 인용",
        ),
    ] {
        if let Some(text) = value["evidence"][field].as_str() {
            write_line(
                stdout,
                format_args!(
                    "{padding}  {}: {}",
                    match locale {
                        CliLocale::English => en,
                        CliLocale::Korean => ko,
                    },
                    terminal_explanation_text(text)
                ),
            )?;
        } else if field == "user_rationale" {
            write_line(
                stdout,
                match (locale, value["evidence"].get(field)) {
                    (CliLocale::English, Some(Value::Null)) => {
                        "User reason is not recorded; agent recommendation does not supply it."
                    }
                    (CliLocale::Korean, Some(Value::Null)) => {
                        "사용자 이유가 기록되지 않았습니다. 에이전트 권고가 이를 대신하지 않습니다."
                    }
                    (CliLocale::English, _) => {
                        "User reason is unavailable in this brief; inspect --json."
                    }
                    (CliLocale::Korean, _) => "사용자 이유는 --json으로 확인하세요.",
                },
            )?;
        }
    }
    Ok(())
}

fn render_authored_reading(
    stdout: &mut dyn Write,
    key: &str,
    value: &Value,
    answers: &Value,
    indent: usize,
    padding: &str,
    locale: CliLocale,
) -> Result<(), Error> {
    write_line(stdout, format_args!("{padding}{key}:"))?;
    if let Some(title) = value["reading_title"].as_str() {
        write_line(stdout, format_args!("{padding}  {title}"))?;
    }
    if let Some(summary) = answers.get("work_summary") {
        render_field(
            stdout,
            match locale {
                CliLocale::English => "Work summary",
                CliLocale::Korean => "작업 요약",
            },
            &json!({"answers":summary}),
            indent + 1,
            locale,
        )?;
    }
    if answers
        .get("provenance")
        .is_some_and(|value| !value.is_null())
    {
        write_line(
            stdout,
            match locale {
                CliLocale::English => {
                    "Host interpretation; grounded reports, not independent verification."
                }
                CliLocale::Korean => {
                    "호스트 해석입니다. 근거 있는 보고이며 독립 검증을 뜻하지 않습니다."
                }
            },
        )?;
    }
    let texts = answers["prose"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|unit| unit["text"].as_str().unwrap_or(""))
        .collect::<Vec<_>>();
    let diagrams = answers["diagrams"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|raw| {
            serde_json::from_value::<volicord_projections::GroundedDiagram>(raw.clone()).map_err(
                |error| Error::with_source("unsupported diagram meaning in explanation", error),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (section, facts) in [("prose", false), ("facts", true)] {
        if facts {
            write_line(
                stdout,
                match locale {
                    CliLocale::English => "Recorded facts and derived states:",
                    CliLocale::Korean => "기록된 사실과 파생 상태:",
                },
            )?;
        }
        for (index, a) in answers[section]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            // A heading printed above still owns its caption position.
            if let Some(text) = a["text"].as_str().filter(|_| {
                facts || a["question"] != "Heading" || a["text"] != value["reading_title"]
            }) {
                write_line(
                    stdout,
                    format_args!("{padding}  {}", terminal_explanation_text(text)),
                )?;
            }
            if !facts {
                for diagram in diagrams.iter().filter(|d| d.caption_unit == index) {
                    let meaning = volicord_projections::diagram_text_localized(
                        diagram,
                        &texts,
                        match locale {
                            CliLocale::English => FixedLocale::English,
                            CliLocale::Korean => FixedLocale::Korean,
                        },
                    )
                    .map_err(Error::new)?;
                    write_line(stdout, terminal_explanation_text(&meaning))?;
                }
            }
        }
    }
    if let Some(provenance) = answers.get("provenance").filter(|p| !p.is_null()) {
        write_line(
            stdout,
            format!(
                "{padding}  publication={} realization={}",
                provenance["publication_id"]
                    .as_str()
                    .unwrap_or("unavailable"),
                provenance["realization_fingerprint"]
                    .as_str()
                    .unwrap_or("unavailable")
            ),
        )?;
    }
    for (unit_index, unit) in answers["prose"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        for (citation_index, c) in unit["citations"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let claim = unit["text"]
                .as_str()
                .and_then(|text| {
                    text.get(
                        c["claim_start_byte"].as_u64().unwrap_or(0) as usize
                            ..c["claim_end_byte"].as_u64().unwrap_or(0) as usize,
                    )
                })
                .unwrap_or("");
            write_line(stdout,format!("{padding}  unit={unit_index} citation={citation_index} claim={} Source={} {}:{}–{} bytes {}–{} {}",
                terminal_explanation_text(claim),c["source_id"].as_str().unwrap_or(""),terminal_explanation_text(c["locator"].as_str().unwrap_or("")),
                c["start_line"],c["end_line"],c["start_byte"],c["end_byte"],c["range_sha256"].as_str().unwrap_or("")))?;
        }
    }
    if answers["applicability"]["publication"] == "readable" {
        let comparison = answers["applicability"]["repository_comparison"]
            .as_str()
            .unwrap_or("not_checked");
        write_line(stdout, match locale {
            CliLocale::English => format!("{padding}Retained publication · repository comparison: {comparison} · original authored basis; semantic impact is unknown after change"),
            CliLocale::Korean => format!("{padding}보존된 설명 · 저장소 비교: {comparison} · 작성 당시 근거이며 변경의 의미상 영향은 알 수 없습니다"),
        })?;
        for range in answers["applicability"]["source_ranges"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["available"] == false)
        {
            let citation = &answers["prose"][range["unit_index"].as_u64().unwrap_or(0) as usize]
                ["citations"][range["citation_index"].as_u64().unwrap_or(0) as usize];
            write_line(
                stdout,
                format!(
                    "{padding}{} {}:{}–{} · {} · {}",
                    match locale {
                        CliLocale::English => "Evidence",
                        CliLocale::Korean => "근거",
                    },
                    terminal_explanation_text(citation["locator"].as_str().unwrap_or("")),
                    citation["start_line"],
                    citation["end_line"],
                    range["limitation"].as_str().unwrap_or("unavailable"),
                    match locale {
                        CliLocale::English => "body unavailable",
                        CliLocale::Korean => "본문 이용 불가",
                    }
                ),
            )?;
        }
    }
    for excerpt in answers["source_excerpts"].as_array().into_iter().flatten() {
        let c = &excerpt["citation"];
        if c["use_kind"] == "observed_execution" {
            write_line(
                stdout,
                format!(
                    "{padding}  {} · {} {}–{} · bytes {}–{} · {} {}",
                    terminal_explanation_text(c["field"].as_str().unwrap_or_default()),
                    match locale {
                        CliLocale::English => "Command output lines",
                        CliLocale::Korean => "명령 출력 행",
                    },
                    c["start_line"],
                    c["end_line"],
                    c["start_byte"],
                    c["end_byte"],
                    match locale {
                        CliLocale::English => "Source observed at (Unix µs):",
                        CliLocale::Korean => "근거 관측 시각 (Unix µs):",
                    },
                    excerpt["observed_at_unix_micros"]
                ),
            )?;
        }
        if let Some(origin) = excerpt["code_origin"].as_object() {
            write_line(stdout,format!("{padding}  {}: {}:{}–{} · revision {} · {} {}–{} · {}",
                match locale {CliLocale::English=>"Verified code origin",CliLocale::Korean=>"검증된 코드 원본"},
                terminal_explanation_text(origin["path"].as_str().unwrap_or_default()),origin["start_line"],origin["end_line"],
                terminal_explanation_text(origin["revision"].as_str().unwrap_or_default()),
                match locale {CliLocale::English=>"Original file bytes",CliLocale::Korean=>"원본 파일 바이트"},origin["start_byte"],origin["end_byte"],
                match locale {CliLocale::English=>"Byte equality only; no current-code correspondence or experiment rerun is established.",
                    CliLocale::Korean=>"바이트 일치만 확인했습니다. 현재 코드 대응이나 실험 재실행을 뜻하지 않습니다."}))?;
        }
        write_line(
            stdout,
            format!(
                "{padding}  {}:{}–{} · {} · {}",
                terminal_explanation_text(c["locator"].as_str().unwrap_or_default()),
                c["start_line"],
                c["end_line"],
                c["use_kind"].as_str().unwrap_or_default(),
                excerpt["comparison"]
                    .as_str()
                    .unwrap_or("historical_observation")
            ),
        )?;
        if excerpt["source_representation"] == "bounded_excerpt" {
            write_line(stdout, match locale {
                CliLocale::English => "Bounded file observation; surrounding code was not retained. Coordinates refer to the repository file.",
                CliLocale::Korean => "제한된 파일 관측이며 주변 코드는 보존되지 않았습니다. 좌표는 저장소 파일 기준입니다.",
            })?;
        }
        if let Some(text) = excerpt["text"].as_str() {
            let safe = terminal_explanation_text(text);
            if safe != text {
                write_line(stdout, match locale {
                    CliLocale::English => "Terminal controls are escaped; --json preserves exact Source bytes.",
                    CliLocale::Korean => "터미널 제어 문자를 이스케이프했습니다. 정확한 Source 바이트는 --json에 있습니다.",
                })?;
            }
            write_line(stdout, safe)?;
        }
        if excerpt["omitted_utf8_bytes"].as_u64().unwrap_or(0) > 0 {
            write_line(
                stdout,
                format!(
                    "{padding}  {}: {}",
                    match locale {
                        CliLocale::English => "Omitted UTF-8 bytes",
                        CliLocale::Korean => "생략된 UTF-8 바이트",
                    },
                    excerpt["omitted_utf8_bytes"]
                ),
            )?;
        }
    }
    if answers["omitted_source_excerpt_count"]
        .as_u64()
        .unwrap_or(0)
        > 0
    {
        write_line(
            stdout,
            format!(
                "{padding}  {}: {}",
                match locale {
                    CliLocale::English => "Omitted cited excerpts",
                    CliLocale::Korean => "생략된 인용 발췌",
                },
                answers["omitted_source_excerpt_count"]
            ),
        )?;
    }
    if let Some(report) = value.get("verification_report") {
        render_verification_report(stdout, report, locale)?;
    }
    Ok(())
}

fn render_resume_fact_heading(stdout: &mut dyn Write, locale: CliLocale) -> Result<(), Error> {
    write_line(
        stdout,
        match locale {
            CliLocale::English => "Recorded facts and derived states:",
            CliLocale::Korean => "기록된 사실과 파생 상태:",
        },
    )
}

fn render_resume_interpretation(
    stdout: &mut dyn Write,
    reference: &Value,
    locale: CliLocale,
) -> Result<(), Error> {
    if !matches!(
        reference["explanation_state"].as_str(),
        Some(
            "current"
                | "stale"
                | "missing"
                | "deleted"
                | "withheld"
                | "unavailable"
                | "unsupported"
                | "corrupt"
        )
    ) {
        return write_line(
            stdout,
            match locale {
                CliLocale::English => {
                    "Host interpretation status is unavailable in this brief; inspect --json."
                }
                CliLocale::Korean => "이 재개 요약의 호스트 해석 상태는 --json으로 확인하세요.",
            },
        );
    }
    write_line(stdout, match (locale, reference["explanation_state"] == "current") {
        (CliLocale::English, true) => "Host interpretation is available separately; use --json for its exact reading reference.",
        (CliLocale::Korean, true) => "호스트 해석은 별도로 읽을 수 있습니다. 정확한 읽기 참조는 --json으로 확인하세요.",
        (CliLocale::English, false) => "Host interpretation is unavailable in the requested language; use --json for its status and reading reference.",
        (CliLocale::Korean, false) => "요청한 언어의 호스트 해석을 사용할 수 없습니다. 상태와 읽기 참조는 --json으로 확인하세요.",
    })
}
