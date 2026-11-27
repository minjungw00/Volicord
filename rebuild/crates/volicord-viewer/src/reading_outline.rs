//! Native outline entries are registered by the headings and cards they describe.
use super::{document_anchor, publication_scope, related_decisions_and_learning_label, text};
use super::{ReaderAnswers, ViewerRequest};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Work,
    Decisions,
    Checks,
}

impl Group {
    fn key(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Decisions => "decisions",
            Self::Checks => "checks",
        }
    }
}

struct Entry {
    group: Group,
    level: u8,
    label: String,
    target: String,
}

#[derive(Default)]
pub(super) struct Outline {
    entries: Vec<Entry>,
}

impl Outline {
    pub(super) fn heading(
        &mut self,
        answers: &ReaderAnswers<'_>,
        group: Group,
        level: u8,
        label: String,
    ) -> String {
        let target = format!(
            "{}-heading-{}",
            document_anchor(answers, "contents"),
            self.entries.len() + 1
        );
        self.entries.push(Entry {
            group,
            level,
            label,
            target: target.clone(),
        });
        target
    }

    pub(super) fn related_card(&mut self, target: &str, label: String) {
        self.entries.push(Entry {
            group: Group::Decisions,
            level: 3,
            label,
            target: target.into(),
        });
    }

    pub(super) fn append(&mut self, related: Self) {
        self.entries.extend(related.entries);
    }

    pub(super) fn render(
        &self,
        r: &ViewerRequest,
        answers: &ReaderAnswers<'_>,
        work: bool,
    ) -> String {
        let entries = &self.entries;
        if entries.is_empty() && !work {
            return String::new();
        }
        let introduction = if work {
            text(r.locale, "Work explanation", "작업 설명")
        } else {
            text(r.locale, "Repository explanation", "저장소 설명")
        };
        let mut contents = format!("<details class=\"document-nav\"{} data-overflow=\"true\"><summary><span class=\"toc-label\">{}</span><span class=\"toc-cue\">{introduction}</span><span class=\"toc-position\"></span><span aria-hidden=\"true\">⌄</span></summary><nav aria-label=\"{}\">",publication_scope(answers),text(r.locale,"Contents","목차"),text(r.locale,"Current document contents","현재 문서 목차"));
        for (group, key, label) in [
            (Group::Work, "reading", introduction),
            (
                Group::Decisions,
                "decisions",
                related_decisions_and_learning_label(r.locale),
            ),
            (
                Group::Checks,
                "checks",
                text(r.locale, "Verification and limits", "검증과 한계"),
            ),
        ] {
            if group == Group::Decisions && !entries.iter().any(|entry| entry.group == group) {
                continue;
            }
            let target = document_anchor(answers, key);
            let group_key = group.key();
            contents.push_str(&format!("<div class=\"work-toc-group\" data-toc-group=\"{group_key}\"><span class=\"toc-caption\"><a href=\"#{target}\">{label}</a></span><ol class=\"toc-primary\">"));
            for (index, entry) in entries
                .iter()
                .filter(|entry| entry.group == group)
                .enumerate()
            {
                let number = if group == Group::Work {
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
        contents
    }
}
