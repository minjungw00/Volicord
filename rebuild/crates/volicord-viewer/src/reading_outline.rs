//! The native outline follows the headings emitted by the document renderer.
use super::{document_anchor, publication_scope, related_decisions_and_learning_label, text};
use super::{ReaderAnswers, ViewerRequest};

struct Entry<'a> {
    group: &'a str,
    level: char,
    label: &'a str,
    target: String,
    heading_offset: Option<usize>,
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let (_, value) = tag.split_once(name)?;
    value.split('"').next()
}

fn entries<'a>(article: &'a str, answers: &ReaderAnswers<'_>) -> Vec<Entry<'a>> {
    let mut result = Vec::new();
    let mut group = "work";
    let mut details_depth = 0usize;
    let mut sections = Vec::new();
    let mut claim_depth = 0usize;
    let mut heading_end = 0;
    let contents = document_anchor(answers, "contents");

    // The article consists of renderer-owned markup and already escaped text.
    // Keep the open disclosure/figure state while moving forward through it.
    for (offset, _) in article.match_indices('<') {
        if offset < heading_end {
            continue;
        }
        let remainder = &article[offset..];
        if remainder.starts_with("<details") {
            details_depth += 1;
        } else if remainder.starts_with("</details>") {
            details_depth = details_depth.saturating_sub(1);
        } else if remainder.starts_with("<section") {
            let selected = remainder.starts_with("<section class=\"diagram-claim\"");
            sections.push(selected);
            claim_depth += usize::from(selected);
            if let Some(next_group) = remainder
                .split_once('>')
                .and_then(|(tag, _)| attribute(tag, " data-reading-group=\""))
            {
                group = next_group;
            }
        } else if remainder.starts_with("</section>") {
            claim_depth -= usize::from(sections.pop() == Some(true));
        } else if remainder.starts_with("<h2") || remainder.starts_with("<h3") {
            let Some((tag, body)) = remainder.split_once('>') else {
                break;
            };
            let level = char::from(tag.as_bytes()[2]);
            if tag.contains("data-toc-group-heading")
                || (level == '3' && !tag.contains("data-toc-entry"))
                || claim_depth > 0
            {
                continue;
            }
            let explicit = attribute(tag, " data-toc-target=\"");
            if details_depth > 0 && explicit.is_none() {
                continue;
            }
            let close = if level == '2' { "</h2>" } else { "</h3>" };
            let Some((body, _)) = body.split_once(close) else {
                break;
            };
            heading_end = offset + tag.len() + 1 + body.len() + close.len();
            // Card summaries start with the title span, including its publication
            // scope. Reuse that span so withdrawal clears the outline copy too.
            let label = if explicit.is_some() {
                body.find("</span>").map_or(body, |end| &body[..end + 7])
            } else {
                body
            };
            result.push(Entry {
                group,
                level,
                label,
                target: explicit.map_or_else(
                    || format!("{contents}-heading-{}", result.len() + 1),
                    str::to_owned,
                ),
                heading_offset: explicit.is_none().then_some(offset + 3),
            });
        }
    }
    result
}

pub(super) fn insert_contents(
    html: &mut String,
    article_start: usize,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    work: bool,
) {
    let article = &html[article_start..];
    let entries = entries(article, answers);
    if entries.is_empty() && !work {
        return;
    }
    let Some(opening_end) = article.find('>').map(|end| end + 1) else {
        return;
    };
    let introduction = if work {
        text(r.locale, "Work explanation", "작업 설명")
    } else {
        text(r.locale, "Repository explanation", "저장소 설명")
    };
    let mut contents = format!("<details class=\"document-nav\"{} data-overflow=\"true\"><summary><span class=\"toc-label\">{}</span><span class=\"toc-cue\">{introduction}</span><span class=\"toc-position\"></span><span aria-hidden=\"true\">⌄</span></summary><nav aria-label=\"{}\">",publication_scope(answers),text(r.locale,"Contents","목차"),text(r.locale,"Current document contents","현재 문서 목차"));
    for (group, key, label) in [
        ("work", "reading", introduction),
        (
            "decisions",
            "decisions",
            related_decisions_and_learning_label(r.locale),
        ),
        (
            "checks",
            "checks",
            text(r.locale, "Verification and limits", "검증과 한계"),
        ),
    ] {
        if group == "decisions" && !entries.iter().any(|entry| entry.group == group) {
            continue;
        }
        let target = document_anchor(answers, key);
        contents.push_str(&format!("<div class=\"work-toc-group\" data-toc-group=\"{group}\"><span class=\"toc-caption\"><a href=\"#{target}\">{label}</a></span><ol class=\"toc-primary\">"));
        for (index, entry) in entries
            .iter()
            .filter(|entry| entry.group == group)
            .enumerate()
        {
            let number = if group == "work" {
                format!("<span class=\"toc-number\">{:02}</span>", index + 1)
            } else {
                String::new()
            };
            contents.push_str(&format!(
                "<li data-level=\"{}\"><a href=\"#{}\">{number}<span>{}</span></a></li>",
                entry.level, entry.target, entry.label
            ));
        }
        contents.push_str("</ol></div>");
    }
    let label = text(r.locale, "Original records and evidence", "원문과 근거");
    let target = document_anchor(answers, "records");
    contents.push_str(&format!("<div class=\"work-toc-group\" data-toc-group=\"records\"><span class=\"toc-caption\"><a href=\"#{target}\">{label}</a></span><ol class=\"toc-records\">"));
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
        if work || section == "audit" {
            contents.push_str(&format!(
                "<li><a href=\"#{}\"><span>{label}</span></a></li>",
                document_anchor(answers, section)
            ));
        }
    }
    contents.push_str("</ol></div></nav></details>");

    let mut rendered = String::with_capacity(article.len() + contents.len());
    rendered.push_str(&article[..opening_end]);
    rendered.push_str(&contents);
    let mut cursor = opening_end;
    for entry in &entries {
        if let Some(offset) = entry.heading_offset {
            rendered.push_str(&article[cursor..offset]);
            rendered.push_str(&format!(" id=\"{}\" tabindex=\"-1\"", entry.target));
            cursor = offset;
        }
    }
    rendered.push_str(&article[cursor..]);
    html.truncate(article_start);
    html.push_str(&rendered);
}
