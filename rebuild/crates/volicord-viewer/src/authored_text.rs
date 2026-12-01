//! Presentation of explicit authored examples and comparison tables. Original
//! unit text, claim offsets, citations and seals remain unchanged. This is not a
//! Markdown/HTML interpreter for Sources, canonical reports or arbitrary links.
use crate::render::{escape, reader_url};
use crate::{ViewerLocale, ViewerRequest, ViewerView};
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{ContextItemId, DecisionId};

#[derive(Clone, Copy, Default)]
pub(crate) enum ReadingDelivery<'a> {
    #[default]
    Live,
    // A snapshot links only to the Work pages bundled in the same document.
    Snapshot(&'a BTreeSet<ContextItemId>),
}

impl ReadingDelivery<'_> {
    pub(crate) fn is_snapshot(self) -> bool {
        matches!(self, Self::Snapshot(_))
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ReferenceTargets<'a> {
    pub(crate) delivery: ReadingDelivery<'a>,
    // Decision links are local to the containing Work article and its cards.
    pub(crate) decisions: Option<&'a BTreeMap<DecisionId, String>>,
}

impl<'a> ReferenceTargets<'a> {
    pub(crate) fn for_request(self, request: &'a ViewerRequest) -> References<'a> {
        References {
            request,
            targets: self,
        }
    }

    pub(crate) fn without_decisions(self) -> Self {
        Self {
            decisions: None,
            ..self
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct References<'a> {
    request: &'a ViewerRequest,
    targets: ReferenceTargets<'a>,
}

enum Reference {
    Work(ContextItemId),
    Decision(DecisionId),
}

impl References<'_> {
    fn write(self, out: &mut String, reference: Reference, label: &str) {
        let korean = self.request.locale == ViewerLocale::Korean;
        match reference {
            Reference::Work(work) => {
                let target = if let ReadingDelivery::Snapshot(included) = self.targets.delivery {
                    if !included.contains(&work) {
                        let note = if korean {
                            "이 스냅샷에 작업 미포함"
                        } else {
                            "Work not included in this snapshot"
                        };
                        out.push_str(&format!(
                            "<span class=\"unavailable-work-reference\">{label} · {note}</span>"
                        ));
                        return;
                    }
                    format!("#work-{work}")
                } else {
                    reader_url(self.request, &ViewerView::Work { work: Some(work) })
                };
                out.push_str(&format!("<a class=\"authored-work-link\" data-work-reference=\"{work}\" href=\"{}\">{label}</a>", escape(&target)));
            }
            Reference::Decision(decision) => {
                if let Some(fragment) = self
                    .targets
                    .decisions
                    .and_then(|targets| targets.get(&decision))
                {
                    out.push_str(&format!(
                        "<a class=\"authored-decision-link\" href=\"#{}\">{label}</a>",
                        escape(fragment)
                    ));
                } else {
                    let note = if korean {
                        "이 화면에서 관련 결정 확인 불가"
                    } else {
                        "Related Decision unavailable here"
                    };
                    out.push_str(&format!(
                        "<span class=\"unavailable-decision-reference\" title=\"{note}\">{label}</span>"
                    ));
                }
            }
        }
    }
}

/// A deliberately selected cell phrase is already authored meaning. A complete
/// row or mixed notation supplies no purpose label: show its exact location.
pub(crate) fn evidence_label(claim: &str, locator: &str, start: usize, end: usize) -> String {
    let phrase = claim.trim();
    if !phrase.is_empty() && !phrase.contains(['|', '\n', '\r', '`', '[', ']']) {
        phrase.to_owned()
    } else {
        let file = locator
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(locator);
        format!("{file}:{start}–{end}")
    }
}

/// Examples and tables start at a paragraph boundary. A closing fence ends
/// an example even when prose follows it on the next line.
/// Rendering never splits the underlying unit or changes claim offsets.
#[cfg(test)]
fn block(text: &str, korean: bool) -> Option<String> {
    formatted(text, None, korean, &[], None)
}

pub(crate) fn with_actions(
    text: &str,
    references: References<'_>,
    actions: &[(usize, usize, String)],
) -> Option<String> {
    formatted(
        text,
        None,
        references.request.locale == ViewerLocale::Korean,
        actions,
        Some(references),
    )
}

/// The full admitted unit supplies context while its exact cited claim selects
/// table rows. Never reconstruct a table from a partial Markdown substring.
pub(crate) fn selected(text: &str, start: usize, end: usize, references: References<'_>) -> String {
    formatted(
        text,
        Some((start, end)),
        references.request.locale == ViewerLocale::Korean,
        &[],
        Some(references),
    )
    .unwrap_or_else(|| inline(text.get(start..end).unwrap_or(""), references))
}

fn formatted(
    text: &str,
    selection: Option<(usize, usize)>,
    korean: bool,
    actions: &[(usize, usize, String)],
    references: Option<References<'_>>,
) -> Option<String> {
    let mut remaining = text;
    let mut output = String::new();
    let mut has_block = false;
    while !remaining.is_empty() {
        let offset = text.len() - remaining.len();
        let mut lines = remaining.split_inclusive('\n');
        let first = lines.next()?;
        let mut end = first.len();
        if first.trim_end_matches(['\r', '\n']).starts_with("```") {
            // Preserve blank lines inside a fence, and keep an incomplete
            // fence as literal text through the end of this unit.
            for line in lines {
                end += line.len();
                if line.trim() == "```" {
                    break;
                }
            }
        } else if !first.trim().is_empty() {
            for line in lines.take_while(|line| !line.trim().is_empty()) {
                end += line.len();
            }
        }
        let part = &remaining[..end];
        remaining = &remaining[end..];
        let local_selection = match selection {
            Some((start, stop)) if start < offset + end && stop > offset => {
                Some((start.saturating_sub(offset), (stop - offset).min(end)))
            }
            Some(_) => continue,
            None => None,
        };
        let local_actions = actions
            .iter()
            .filter(|(start, stop, _)| *start < offset + end && *stop > offset)
            .map(|(start, stop, action)| {
                (
                    start.saturating_sub(offset),
                    (*stop - offset).min(end),
                    action.as_str(),
                )
            })
            .collect::<Vec<_>>();
        if let Some(rendered) =
            block_selection(part, local_selection, korean, &local_actions, references)
        {
            has_block = true;
            output.push_str(&rendered);
        } else {
            let visible =
                local_selection.map_or(part, |(start, stop)| part.get(start..stop).unwrap_or(""));
            if !visible.trim().is_empty() {
                let content = if part.contains("```") {
                    escape(visible.trim())
                } else {
                    render_inline(visible.trim(), references)
                };
                output.push_str(&format!("<p>{content}</p>"));
            }
        }
    }
    has_block.then_some(output)
}

fn block_selection(
    text: &str,
    selection: Option<(usize, usize)>,
    korean: bool,
    actions: &[(usize, usize, &str)],
    references: Option<References<'_>>,
) -> Option<String> {
    let lines: Vec<_> = text.trim().lines().collect();
    if let Some(language) = lines.first()?.strip_prefix("```") {
        if lines.len() < 3
            || lines.last()?.trim() != "```"
            || !language
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
            || lines[1..lines.len() - 1]
                .iter()
                .any(|line| line.trim() == "```")
        {
            return None;
        }
        let original = lines[1..lines.len() - 1].join("\n");
        let display = if language.eq_ignore_ascii_case("json") {
            pretty_json_example(&original).unwrap_or(original)
        } else {
            original
        };
        return Some(format!(
            "<pre class=\"authored-example\" tabindex=\"0\"><code data-example-language=\"{}\">{}</code></pre>",
            escape(language), escape(&display)
        ));
    }
    if lines.len() < 3 {
        return None;
    }
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|line| cells(line))
        .collect::<Option<_>>()?;
    let columns = rows.first()?.len();
    if columns < 2
        || rows.iter().any(|row| row.len() != columns)
        || !rows[1].iter().all(|cell| {
            let separator = cell.trim_matches(':');
            separator.len() >= 3 && separator.bytes().all(|c| c == b'-')
        })
    {
        return None;
    }
    let label = if korean {
        "설명 비교표"
    } else {
        "Explanation comparison table"
    };
    let fit = if columns + usize::from(!actions.is_empty()) <= 3 {
        " data-table-fit=\"compact\""
    } else {
        ""
    };
    let mut html = format!("<div class=\"authored-table-scroll\" role=\"region\" aria-label=\"{label}\" tabindex=\"0\"><table class=\"authored-table\"{fit}><thead><tr>");
    for cell in &rows[0] {
        html.push_str(&format!(
            "<th scope=\"col\">{}</th>",
            render_inline(cell, references)
        ));
    }
    if !actions.is_empty() {
        html.push_str(if korean {
            "<th scope=\"col\">근거</th>"
        } else {
            "<th scope=\"col\">Evidence</th>"
        });
    }
    html.push_str("</tr></thead><tbody>");
    let mut offset = text.len() - text.trim_start().len();
    let original_lines: Vec<_> = text.trim().split_inclusive('\n').collect();
    for (index, row) in rows.iter().enumerate() {
        let end = offset + original_lines[index].trim_end_matches(['\r', '\n']).len();
        if index < 2 {
            offset += original_lines[index].len();
            continue;
        }
        let selected = selection.is_some_and(|(start, stop)| {
            (start != 0 || stop != text.len()) && start < end && stop > offset
        });
        html.push_str(if selected {
            "<tr class=\"claim-selected\" aria-current=\"true\">"
        } else {
            "<tr>"
        });
        for cell in row {
            html.push_str(&format!("<td>{}</td>", render_inline(cell, references)));
        }
        if !actions.is_empty() {
            html.push_str("<td class=\"table-evidence-actions\">");
            for (_, _, action) in actions
                .iter()
                .filter(|(start, stop, _)| *start < end && *stop > offset)
            {
                html.push_str(action);
            }
            html.push_str("</td>");
        }
        html.push_str("</tr>");
        offset += original_lines[index].len();
    }
    html.push_str("</tbody></table></div>");
    Some(html)
}

/// Change only insignificant whitespace in a complete one-line JSON example.
/// Serializing a parsed value would change numbers, key order or duplicate keys.
fn pretty_json_example(text: &str) -> Option<String> {
    let text = text.trim();
    if text.contains(['\n', '\r']) || !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let limit = (text.len() * 4).max(1024);
    let mut output = String::new();
    let mut chars = text.chars().peekable();
    let mut parents = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    while let Some(character) = chars.next() {
        if quoted {
            output.push(character);
            quoted = character != '"' || escaped;
            escaped = character == '\\' && !escaped;
            continue;
        }
        match character {
            '"' => {
                quoted = true;
                output.push(character);
            }
            '{' | '[' => {
                output.push(character);
                while chars.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
                let empty = matches!(chars.peek(), Some('}' | ']'));
                parents.push(empty);
                if parents.len() > 64 {
                    return None;
                }
                if !empty {
                    json_newline(&mut output, parents.len());
                }
            }
            '}' | ']' => {
                if !parents.pop()? {
                    json_newline(&mut output, parents.len());
                }
                output.push(character);
            }
            ',' => {
                output.push(',');
                json_newline(&mut output, parents.len());
            }
            ':' => output.push_str(": "),
            ' ' | '\t' => {}
            _ => output.push(character),
        }
        if output.len() > limit {
            return None;
        }
    }
    Some(output)
}

fn json_newline(output: &mut String, depth: usize) {
    output.push('\n');
    output.extend(std::iter::repeat_n(' ', depth * 2));
}

/// Only explicit local Work and related Decision references are navigation. Everything else,
/// including HTTP/HTML/JavaScript and malformed references, stays literal text.
/// The caller supplies the exact destinations present in the reading surface.
pub(crate) fn inline(text: &str, references: References<'_>) -> String {
    render_inline(text, Some(references))
}

/// Compact cards render identifiers and reference labels without nested links.
pub(crate) fn code_only(text: &str) -> String {
    render_inline(text, None)
}

fn render_inline(text: &str, references: Option<References<'_>>) -> String {
    if text
        .lines()
        .any(|line| line.trim_start().starts_with("```"))
    {
        return escape(text);
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(['`', '[']) {
        out.push_str(&escape(&rest[..start]));
        rest = &rest[start..];
        if rest.starts_with('`') {
            let width = rest.bytes().take_while(|byte| *byte == b'`').count();
            let delimiter = &rest[..width];
            let line = rest[width..].split(['\n', '\r']).next().unwrap_or("");
            let closing = line.match_indices(delimiter).find_map(|(end, _)| {
                (end > 0
                    && line.as_bytes().get(end - 1) != Some(&b'`')
                    && line.as_bytes().get(end + width) != Some(&b'`')
                    && !line[..end].trim().is_empty())
                .then_some(end)
            });
            if let Some(end) = closing {
                out.push_str("<code>");
                out.push_str(&escape(&line[..end]));
                out.push_str("</code>");
                rest = &rest[width + end + width..];
            } else {
                out.push_str(delimiter);
                rest = &rest[width..];
            }
            continue;
        }
        if let Some((label, reference)) = rest[1..].split_once("](") {
            if !label.is_empty() && !label.contains(['[', ']', '\n', '\r']) {
                if let Some((reference, remainder)) = parse_reference(reference) {
                    let label = escape(label);
                    if let Some(references) = references {
                        references.write(&mut out, reference, &label);
                    } else {
                        out.push_str(&label);
                    }
                    rest = remainder;
                    continue;
                }
            }
        }
        out.push('[');
        rest = &rest[1..];
    }
    out.push_str(&escape(rest));
    out
}

fn parse_reference(text: &str) -> Option<(Reference, &str)> {
    let (kind, tail) = text.split_once(':')?;
    let (id, remainder) = tail.split_once(')')?;
    if id.len() != 32
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    let mut bytes = [0; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&id[index * 2..index * 2 + 2], 16).ok()?;
    }
    let reference = match kind {
        "work" => Reference::Work(ContextItemId::from_bytes(bytes)),
        "decision" => Reference::Decision(DecisionId::from_bytes(bytes)),
        _ => return None,
    };
    Some((reference, remainder))
}

fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
            }
            '|' => {
                cells.push(cell.trim().into());
                cell.clear();
            }
            _ => cell.push(c),
        }
    }
    cells.push(cell.trim().into());
    Some(cells)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evidence_names_preserve_authored_roles_or_exact_locations_without_inference() {
        assert_eq!(
            evidence_label("Initial setup", "src/entry.py", 4, 19),
            "Initial setup"
        );
        assert_eq!(
            evidence_label("dispatch", "src/entry.py", 25, 40),
            "dispatch"
        );
        assert_eq!(
            evidence_label(
                "| CLI | Initial setup and dispatch |\n",
                "src/entry.py",
                4,
                19
            ),
            "entry.py:4–19"
        );
        assert_eq!(
            evidence_label("[x](work:id)", "src/entry.py", 25, 40),
            "entry.py:25–40"
        );
    }
    #[test]
    fn row_selection_uses_exact_utf8_coordinates_including_crlf() {
        let text = "| 이름 | 값 |\r\n| --- | --- |\r\n| 첫째 | A |\r\n| 둘째 | B |\r\n";
        let start = text.find("| 둘째").expect("row");
        let request = request(ViewerLocale::Korean);
        let rendered = selected(
            text,
            start,
            text.len(),
            ReferenceTargets::default().for_request(&request),
        );
        assert_eq!(rendered.matches("class=\"claim-selected\"").count(), 1);
        assert!(rendered.contains("aria-current=\"true\"><td>둘째</td>"));
        assert!(rendered.contains("<td>첫째</td>"));
    }
    fn request(locale: ViewerLocale) -> ViewerRequest {
        ViewerRequest {
            project_id: volicord_context::ProjectId::from_bytes([1; 16]),
            locale,
            requested_language: "fr".into(),
            view: ViewerView::Overview,
            guarded_request: None,
        }
    }

    #[test]
    fn only_explicit_internal_work_links_are_resolved_without_dead_native_fragments() {
        let work = ContextItemId::from_bytes([1; 16]);
        let request = request(ViewerLocale::English);
        let prose = format!("Read [Current <title>](work:{work}); [unsafe](javascript:alert(1)); [external](https://example.com).");
        let live = inline(&prose, ReferenceTargets::default().for_request(&request));
        assert!(live.contains("Current &lt;title&gt;</a>"));
        assert!(live.contains(&format!("work={work}&amp;project={}", request.project_id)));
        assert!(!live.contains("href=\"javascript:"));
        assert!(!live.contains("href=\"https:"));
        let empty = BTreeSet::new();
        let missing = ReferenceTargets {
            delivery: ReadingDelivery::Snapshot(&empty),
            decisions: None,
        }
        .for_request(&request);
        let output = inline(&prose, missing);
        assert!(!output.contains("href=\"#work-"));
        assert!(output.contains("Work not included in this snapshot"));
        let included = BTreeSet::from([work]);
        let native = ReferenceTargets {
            delivery: ReadingDelivery::Snapshot(&included),
            decisions: None,
        }
        .for_request(&request);
        assert!(inline(&prose, native).contains(&format!("href=\"#work-{work}\"")));
        let fenced = with_actions(&format!("```sh\n[Literal](work:{work})\n```"), native, &[])
            .expect("fence");
        assert!(!fenced.contains("authored-work-link"));
        for text in [
            "[bad](work:x)",
            "[bad](work:0000000000000000000000000000000g)",
            "[bad](work:00000000000000000000000000000001?project=foreign)",
            "[bad](work:0000000000000000000000000000000A)",
        ] {
            assert_eq!(inline(text, native), text);
        }
    }

    #[test]
    fn decision_references_use_the_current_work_targets_in_prose_and_tables() {
        let id = DecisionId::from_bytes([1; 16]);
        let other = DecisionId::from_bytes([2; 16]);
        let request = request(ViewerLocale::Korean);
        let prose = format!("Read [선택 <이유>](decision:{id}) or [elsewhere](decision:{other}).");
        let decisions = BTreeMap::from([(id, "reader-exact-decision".into())]);
        let targets = ReferenceTargets {
            decisions: Some(&decisions),
            ..ReferenceTargets::default()
        };
        let local = targets.for_request(&request);
        let output = inline(&prose, local);
        assert!(output.contains("href=\"#reader-exact-decision\">선택 &lt;이유&gt;</a>"));
        assert!(output.contains("unavailable-decision-reference"));
        let table = format!("| 선택 | 근거 |\n| --- | --- |\n| [이유](decision:{id}) | 본문 |");
        let output = with_actions(&table, local, &[]).expect("table");
        assert!(output.contains("href=\"#reader-exact-decision\">이유</a>"));
        let outside = targets.without_decisions().for_request(&request);
        let claim = selected(&table, 0, table.len(), outside);
        assert!(claim.contains("unavailable-decision-reference"));
        assert!(!claim.contains("href=\"#reader-exact-decision\""));
        let malformed = format!("[bad](decision:{id}?scope=other)");
        assert_eq!(inline(&malformed, local), malformed);
        assert_eq!(code_only(&format!("[summary](decision:{id})")), "summary");
    }
    #[test]
    fn explicit_examples_escape_code_without_interpreting_or_executing_it() {
        let output = block(
            "```json\n{\"unset\": null, \"empty\": \"\", \"html\": \"<script>\"}\n```",
            false,
        )
        .expect("example");
        assert!(output.contains("data-example-language=\"json\""));
        assert!(output.contains("&lt;script&gt;"));
        assert!(!output.contains("<script>"));
        assert!(output.contains("null"));
    }
    #[test]
    fn json_examples_keep_literal_values_order_and_duplicate_keys() {
        let original =
            r#"{"b":1.00e+03,"a":"inside , {} \\ \"","b":-0,"empty":{},"list":[null,""]}"#;
        let formatted = pretty_json_example(original).expect("complete JSON object");
        assert_eq!(
            formatted,
            concat!(
                "{\n  \"b\": 1.00e+03,\n",
                "  ",
                r#""a": "inside , {} \\ \"","#,
                "\n",
                "  \"b\": -0,\n  \"empty\": {},\n  \"list\": [\n    null,\n    \"\"\n  ]\n}"
            )
        );
        for text in ["{unfinished}", "{\n  \"x\": 1\n}", "{} {}", "true"] {
            assert_eq!(pretty_json_example(text), None);
        }
    }
    #[test]
    fn tables_keep_multilingual_cells_and_escaped_pipes_without_active_markup() {
        let output = block("| 입력 | 결과 |\n| :--- | ---: |\n| A \\| B | <img src=x onerror=alert(1)> |\n| λ | 중단 |", true).expect("table");
        assert!(output.contains("<th scope=\"col\">입력</th>"));
        assert!(output.contains("<td>A | B</td>"));
        assert!(output.contains("<td>λ</td>"));
        assert!(!output.contains("<img"));
    }
    #[test]
    fn closing_example_fence_separates_following_prose_without_a_blank_line() {
        for (korean, prose) in [(false, "Read the result."), (true, "결과를 확인합니다.")] {
            let input = format!(
                "Example\n\n```sh\nsed -n '<literal>' input | jq '.'\n```\n{prose}\n\n```json\n{{\"ok\":true}}\n```"
            );
            let output = block(&input, korean).expect("two examples");
            assert!(output.contains("data-example-language=\"sh\">sed -n &#39;&lt;literal&gt;&#39; input | jq &#39;.&#39;</code></pre>"));
            assert!(output.contains(&format!("<p>{prose}</p>")));
            assert!(output.contains("data-example-language=\"json\""));
            assert!(!output.contains("```"));
        }
    }
    #[test]
    fn incomplete_or_mixed_formats_fall_back_without_losing_text() {
        for input in [
            "plain prose",
            "```sh\nmissing end",
            "```<script>\na\n```",
            "| a | b |\n| --- | --- |\n| missing |",
            "Prose\n| a | b |\n| --- | --- |\n| c | d |",
            "```\na\n``` other",
        ] {
            assert!(block(input, false).is_none(), "{input}");
        }
    }
}
